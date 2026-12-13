# SPDX-License-Identifier: Apache-2.0
"""Independent checker for the demarpitman.ai approval rules, version 2."""

import datetime
import hashlib
import os
import re
import stat
import sys

INT64_MIN = -9223372036854775808
INT64_MAX = 9223372036854775807
MAX_JSON_DEPTH = 128

FACETS = frozenset({
    "domain",
    "concept",
    "technology",
    "platform",
    "methodology",
    "lifecycle",
    "work_kind",
    "event_kind",
    "evidence_kind",
    "relation",
    "check_method",
})

CATALOGUE_GROUPS = (
    "sections",
    "vocabulary",
    "collections",
    "works",
    "events",
    "relations",
)

RULE2_STRING = "sha256 and sha3-512"
WORKS_FORMAT = "demarpitman.ai works.json, version 4"
RELEASE_FORMAT = "demarpitman.ai public release manifest, version 3"

ID_RE = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
EDITION_RE = re.compile(r"[1-9][0-9]{0,3}")
MANIFEST_NAME_RE = re.compile(r"([0-9]{4})\.json")
DATE_RE = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
HEX64_RE = re.compile(r"[0-9a-f]{64}")
HEX128_RE = re.compile(r"[0-9a-f]{128}")
TRUSTED_LINE_RE = re.compile(r"([0-9a-f]{64})  ([0-9]{4}\.json)")
JSON_NUMBER_RE = re.compile(
    r"-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?"
)
HEX4_RE = re.compile(r"[0-9a-fA-F]{4}")

SIMPLE_ESCAPES = {
    '"': '"',
    "\\": "\\",
    "/": "/",
    "b": "\b",
    "f": "\f",
    "n": "\n",
    "r": "\r",
    "t": "\t",
}

CANONICAL_ESCAPES = {
    '"': '\\"',
    "\\": "\\\\",
    "\b": "\\b",
    "\t": "\\t",
    "\n": "\\n",
    "\f": "\\f",
    "\r": "\\r",
}


class CheckerUsageError(Exception):
    """Raised when checks cannot run (exit status 2)."""


class StrictJsonError(Exception):
    """Raised when a file is not strict JSON per section 2."""


class NonIntNumber:
    """Represents a valid RFC 8259 JSON number that is not a section-2 integer."""

    __slots__ = ("raw",)

    def __init__(self, raw):
        self.raw = raw


def is_strict_int(value):
    return type(value) is int


def is_valid_id(value):
    return type(value) is str and ID_RE.fullmatch(value) is not None


def parse_catalogue_key(value):
    """Return (kind, facet_or_none, id_str) if value is a catalogue key, else None."""
    if type(value) is not str:
        return None
    parts = value.split(":")
    if len(parts) == 2:
        kind, id_part = parts
        if kind in ("section", "collection", "work", "event", "relation") and is_valid_id(id_part):
            return (kind, None, id_part)
    elif len(parts) == 3:
        kind, facet, id_part = parts
        if kind == "term" and facet in FACETS and is_valid_id(id_part):
            return ("term", facet, id_part)
    return None


def is_valid_date(value):
    if type(value) is not str:
        return False
    m = DATE_RE.fullmatch(value)
    if not m:
        return False
    year = int(m.group(1))
    month = int(m.group(2))
    day = int(m.group(3))
    if year < 1 or year > 9999:
        return False
    try:
        datetime.date(year, month, day)
    except ValueError:
        return False
    return True


def is_hex64(value):
    return type(value) is str and HEX64_RE.fullmatch(value) is not None


def is_hex128(value):
    return type(value) is str and HEX128_RE.fullmatch(value) is not None


def _parse_json_string(text, pos, n):
    """Parse a strict RFC 8259 JSON string starting at the opening quote."""
    pos += 1  # skip opening '"'
    out = []
    chunk_start = pos
    while pos < n:
        ch = text[pos]
        if ch == '"':
            if pos > chunk_start:
                out.append(text[chunk_start:pos])
            return "".join(out), pos + 1
        if ch == "\\":
            if pos > chunk_start:
                out.append(text[chunk_start:pos])
            pos += 1
            if pos >= n:
                raise StrictJsonError("unterminated escape sequence")
            esc = text[pos]
            if esc in SIMPLE_ESCAPES:
                out.append(SIMPLE_ESCAPES[esc])
                pos += 1
            elif esc == "u":
                hex_part = text[pos + 1 : pos + 5]
                if len(hex_part) != 4 or HEX4_RE.fullmatch(hex_part) is None:
                    raise StrictJsonError("invalid \\u escape")
                code = int(hex_part, 16)
                pos += 5
                if 0xD800 <= code <= 0xDBFF:
                    if pos + 6 > n or text[pos : pos + 2] != "\\u":
                        raise StrictJsonError("lone high surrogate")
                    low_hex = text[pos + 2 : pos + 6]
                    if HEX4_RE.fullmatch(low_hex) is None:
                        raise StrictJsonError("invalid surrogate escape")
                    low = int(low_hex, 16)
                    if not (0xDC00 <= low <= 0xDFFF):
                        raise StrictJsonError("high surrogate not followed by low surrogate")
                    cp = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00)
                    out.append(chr(cp))
                    pos += 6
                elif 0xDC00 <= code <= 0xDFFF:
                    raise StrictJsonError("lone low surrogate")
                else:
                    out.append(chr(code))
            else:
                raise StrictJsonError("invalid escape character")
            chunk_start = pos
        elif ord(ch) < 0x20:
            raise StrictJsonError("unescaped control character in string")
        else:
            pos += 1
    raise StrictJsonError("unterminated string")


def parse_strict_json(raw_bytes):
    """Parse bytes as strict JSON per section 2 (iterative, stack-safe)."""
    if raw_bytes.startswith(b"\xef\xbb\xbf"):
        raise StrictJsonError("UTF-8 BOM is not allowed")
    try:
        text = raw_bytes.decode("utf-8", errors="strict")
    except UnicodeDecodeError as exc:
        raise StrictJsonError("invalid UTF-8") from exc

    n = len(text)
    pos = 0

    def skip_ws(p):
        while p < n and text[p] in " \t\n\r":
            p += 1
        return p

    stack = []  # entries: ["array", list] or ["object", dict, pending_key]
    root = None
    has_root = False
    state = "VALUE"  # "VALUE", "KEY", "AFTER_VALUE"

    def attach(val):
        nonlocal root, has_root
        if not stack:
            root = val
            has_root = True
        else:
            frame = stack[-1]
            if frame[0] == "array":
                frame[1].append(val)
            else:
                frame[1][frame[2]] = val
                frame[2] = None

    while True:
        pos = skip_ws(pos)
        if state == "VALUE":
            if pos >= n:
                raise StrictJsonError("unexpected end of input")
            ch = text[pos]
            if ch == "{":
                if len(stack) >= MAX_JSON_DEPTH:
                    raise CheckerUsageError(
                        f"JSON nesting exceeds maximum depth of {MAX_JSON_DEPTH}"
                    )
                pos = skip_ws(pos + 1)
                if pos < n and text[pos] == "}":
                    pos += 1
                    attach({})
                    state = "AFTER_VALUE"
                else:
                    stack.append(["object", {}, None])
                    state = "KEY"
            elif ch == "[":
                if len(stack) >= MAX_JSON_DEPTH:
                    raise CheckerUsageError(
                        f"JSON nesting exceeds maximum depth of {MAX_JSON_DEPTH}"
                    )
                pos = skip_ws(pos + 1)
                if pos < n and text[pos] == "]":
                    pos += 1
                    attach([])
                    state = "AFTER_VALUE"
                else:
                    stack.append(["array", []])
                    state = "VALUE"
            elif ch == '"':
                val, pos = _parse_json_string(text, pos, n)
                attach(val)
                state = "AFTER_VALUE"
            elif ch == "t":
                if text[pos : pos + 4] == "true":
                    pos += 4
                    attach(True)
                    state = "AFTER_VALUE"
                else:
                    raise StrictJsonError("invalid literal")
            elif ch == "f":
                if text[pos : pos + 5] == "false":
                    pos += 5
                    attach(False)
                    state = "AFTER_VALUE"
                else:
                    raise StrictJsonError("invalid literal")
            elif ch == "n":
                if text[pos : pos + 4] == "null":
                    pos += 4
                    attach(None)
                    state = "AFTER_VALUE"
                else:
                    raise StrictJsonError("invalid literal")
            elif ch == "-" or ("0" <= ch <= "9"):
                m = JSON_NUMBER_RE.match(text, pos)
                if m is None:
                    raise StrictJsonError("invalid number")
                lex = m.group(0)
                pos = m.end()
                if (
                    "." not in lex
                    and "e" not in lex
                    and "E" not in lex
                    and lex != "-0"
                    and len(lex) <= 20
                ):
                    ival = int(lex)
                    if INT64_MIN <= ival <= INT64_MAX:
                        val = ival
                    else:
                        val = NonIntNumber(lex)
                else:
                    val = NonIntNumber(lex)
                attach(val)
                state = "AFTER_VALUE"
            else:
                raise StrictJsonError("unexpected token")
        elif state == "KEY":
            if pos >= n or text[pos] != '"':
                raise StrictJsonError("expected object member name")
            key, pos = _parse_json_string(text, pos, n)
            frame = stack[-1]
            if key in frame[1]:
                raise StrictJsonError("duplicate member name")
            pos = skip_ws(pos)
            if pos >= n or text[pos] != ":":
                raise StrictJsonError("expected ':' after member name")
            pos += 1
            frame[2] = key
            state = "VALUE"
        elif state == "AFTER_VALUE":
            if not stack:
                break
            if pos >= n:
                raise StrictJsonError("unterminated container")
            ch = text[pos]
            frame = stack[-1]
            if frame[0] == "array":
                if ch == ",":
                    pos += 1
                    state = "VALUE"
                elif ch == "]":
                    pos += 1
                    completed = stack.pop()[1]
                    attach(completed)
                    state = "AFTER_VALUE"
                else:
                    raise StrictJsonError("expected ',' or ']'")
            else:
                if ch == ",":
                    pos += 1
                    state = "KEY"
                elif ch == "}":
                    pos += 1
                    completed = stack.pop()[1]
                    attach(completed)
                    state = "AFTER_VALUE"
                else:
                    raise StrictJsonError("expected ',' or '}'")

    if not has_root:
        raise StrictJsonError("empty input")
    pos = skip_ws(pos)
    if pos != n:
        raise StrictJsonError("trailing characters after top-level value")
    return root


def encode_json_string(s):
    """Encode a Python string per section 4 string rules."""
    out = ['"']
    for ch in s:
        esc = CANONICAL_ESCAPES.get(ch)
        if esc is not None:
            out.append(esc)
        else:
            cp = ord(ch)
            if cp < 0x20:
                out.append(f"\\u{cp:04x}")
            else:
                out.append(ch)
    out.append('"')
    return "".join(out)


def canonical_bytes(value):
    """Serialize a valid published-form value to canonical UTF-8 bytes per section 4."""
    out = []
    stack = [("val", value)]
    while stack:
        kind, item = stack.pop()
        if kind == "raw":
            out.append(item)
            continue
        t = type(item)
        if t is dict:
            out.append("{")
            items = sorted(item.items(), key=lambda kv: kv[0].encode("utf-8"))
            stack.append(("raw", "}"))
            for i in range(len(items) - 1, -1, -1):
                k, v = items[i]
                stack.append(("val", v))
                stack.append(("raw", encode_json_string(k) + ":"))
                if i > 0:
                    stack.append(("raw", ","))
        elif t is list:
            out.append("[")
            stack.append(("raw", "]"))
            for i in range(len(item) - 1, -1, -1):
                stack.append(("val", item[i]))
                if i > 0:
                    stack.append(("raw", ","))
        elif t is str:
            out.append(encode_json_string(item))
        elif t is int:
            out.append(str(item))
        elif item is True:
            out.append("true")
        elif item is False:
            out.append("false")
        elif item is None:
            out.append("null")
        else:
            raise AssertionError(f"Unexpected value type in canonical_bytes: {t}")
    return "".join(out).encode("utf-8")


def dump_report_json(value):
    """Serialize the report object as strict UTF-8 JSON (preserving insertion order)."""
    out = []
    stack = [("val", value)]
    while stack:
        kind, item = stack.pop()
        if kind == "raw":
            out.append(item)
            continue
        t = type(item)
        if t is dict:
            out.append("{")
            items = list(item.items())
            stack.append(("raw", "}"))
            for i in range(len(items) - 1, -1, -1):
                k, v = items[i]
                stack.append(("val", v))
                stack.append(("raw", encode_json_string(k) + ":"))
                if i > 0:
                    stack.append(("raw", ","))
        elif t is list:
            out.append("[")
            stack.append(("raw", "]"))
            for i in range(len(item) - 1, -1, -1):
                stack.append(("val", item[i]))
                if i > 0:
                    stack.append(("raw", ","))
        elif t is str:
            out.append(encode_json_string(item))
        elif t is int:
            out.append(str(item))
        elif item is True:
            out.append("true")
        elif item is False:
            out.append("false")
        elif item is None:
            out.append("null")
        else:
            raise AssertionError(f"Unexpected value type in dump_report_json: {t}")
    return "".join(out)


def has_only_allowed_values(root):
    """Return True iff every value anywhere in root is dict, list, str, strict int, bool, or None."""
    stack = [root]
    while stack:
        v = stack.pop()
        t = type(v)
        if t is dict:
            stack.extend(v.values())
        elif t is list:
            stack.extend(v)
        elif t is str or t is int or t is bool or v is None:
            continue
        else:
            return False
    return True


def is_valid_classes(value):
    if type(value) is not dict:
        return False
    for facet, ids in value.items():
        if facet not in FACETS:
            return False
        if type(ids) is not list:
            return False
        for id_item in ids:
            if not is_valid_id(id_item):
                return False
    return True


def is_valid_record(group, elem, key_counts):
    """Validate a single catalogue element against section 3."""
    if type(elem) is not dict:
        return False
    if "key" not in elem:
        return False
    key = elem["key"]
    parsed_key = parse_catalogue_key(key)
    if parsed_key is None:
        return False
    if key_counts.get(key, 0) != 1:
        return False

    kind, key_facet, key_id = parsed_key

    # Check published form value types (everything except top-level 'approval').
    pub = {k: v for k, v in elem.items() if k != "approval"}
    if not has_only_allowed_values(pub):
        return False

    if group == "sections":
        return kind == "section"

    if group == "vocabulary":
        if kind != "term":
            return False
        return elem.get("facet") == key_facet and elem.get("id") == key_id

    if group == "collections":
        if kind != "collection":
            return False
        if elem.get("id") != key_id:
            return False
        if "classes" in elem and not is_valid_classes(elem["classes"]):
            return False
        return True

    if group == "works":
        if kind != "work":
            return False
        if elem.get("id") != key_id:
            return False
        colls = elem.get("collections")
        if type(colls) is not list or not all(is_valid_id(c) for c in colls):
            return False
        if not is_valid_id(elem.get("kind")):
            return False
        if "lifecycle" in elem and not is_valid_id(elem["lifecycle"]):
            return False
        if "classes" in elem and not is_valid_classes(elem["classes"]):
            return False
        return True

    if group == "events":
        if kind != "event":
            return False
        if elem.get("id") != key_id:
            return False
        has_work = "work" in elem
        has_coll = "collection" in elem
        if has_work == has_coll:
            return False
        if has_work and not is_valid_id(elem["work"]):
            return False
        if has_coll and not is_valid_id(elem["collection"]):
            return False
        if not is_valid_id(elem.get("kind")):
            return False
        if "evidence" in elem:
            ev = elem["evidence"]
            if type(ev) is not list:
                return False
            for item in ev:
                if type(item) is not dict:
                    return False
                if not is_valid_id(item.get("kind")):
                    return False
                if "check" in item:
                    chk = item["check"]
                    if type(chk) is not dict or not is_valid_id(chk.get("method")):
                        return False
                if "target" in item and not is_valid_id(item["target"]):
                    return False
        return True

    if group == "relations":
        if kind != "relation":
            return False
        if elem.get("id") != key_id:
            return False
        if not is_valid_id(elem.get("source")):
            return False
        if not is_valid_id(elem.get("target")):
            return False
        if not is_valid_id(elem.get("type")):
            return False
        return True

    return False


def record_references(group, pub):
    """Compute the set of referenced catalogue keys from a valid record's published form (§10)."""
    refs = set()
    if group in ("sections", "vocabulary"):
        return refs
    if group == "collections":
        if "classes" in pub:
            for facet, ids in pub["classes"].items():
                for id_item in ids:
                    refs.add(f"term:{facet}:{id_item}")
        return refs
    if group == "works":
        for c in pub["collections"]:
            refs.add(f"collection:{c}")
        refs.add(f"term:work_kind:{pub['kind']}")
        if "lifecycle" in pub:
            refs.add(f"term:lifecycle:{pub['lifecycle']}")
        if "classes" in pub:
            for facet, ids in pub["classes"].items():
                for id_item in ids:
                    refs.add(f"term:{facet}:{id_item}")
        return refs
    if group == "events":
        if "work" in pub:
            refs.add(f"work:{pub['work']}")
        else:
            refs.add(f"collection:{pub['collection']}")
        refs.add(f"term:event_kind:{pub['kind']}")
        if "evidence" in pub:
            for item in pub["evidence"]:
                refs.add(f"term:evidence_kind:{item['kind']}")
                if "check" in item:
                    refs.add(f"term:check_method:{item['check']['method']}")
                if "target" in item:
                    refs.add(f"work:{item['target']}")
        return refs
    if group == "relations":
        refs.add(f"work:{pub['source']}")
        refs.add(f"work:{pub['target']}")
        refs.add(f"term:relation:{pub['type']}")
        return refs
    return refs


def parse_args(argv):
    """Parse exact CLI arguments per section 12."""
    package_dir = None
    edition_str = None
    trusted_path = None
    i = 0
    n = len(argv)
    while i < n:
        arg = argv[i]
        if arg == "--package":
            if package_dir is not None:
                raise CheckerUsageError("repeated argument: --package")
            if i + 1 >= n:
                raise CheckerUsageError("missing value for --package")
            package_dir = argv[i + 1]
            i += 2
        elif arg == "--edition":
            if edition_str is not None:
                raise CheckerUsageError("repeated argument: --edition")
            if i + 1 >= n:
                raise CheckerUsageError("missing value for --edition")
            edition_str = argv[i + 1]
            i += 2
        elif arg == "--trusted-manifests":
            if trusted_path is not None:
                raise CheckerUsageError("repeated argument: --trusted-manifests")
            if i + 1 >= n:
                raise CheckerUsageError("missing value for --trusted-manifests")
            trusted_path = argv[i + 1]
            i += 2
        else:
            raise CheckerUsageError(f"unexpected argument: {arg}")

    if package_dir is None:
        raise CheckerUsageError("missing required argument: --package")
    if edition_str is None:
        raise CheckerUsageError("missing required argument: --edition")
    if EDITION_RE.fullmatch(edition_str) is None:
        raise CheckerUsageError("malformed --edition value")

    return package_dir, int(edition_str), trusted_path


def read_file_bytes(path, label):
    if not os.path.isfile(path):
        raise CheckerUsageError(f"{label} is missing or not a file")
    try:
        with open(path, "rb") as f:
            return f.read()
    except OSError as exc:
        raise CheckerUsageError(f"cannot read {label}: {exc}") from exc


def require_package_dir(path, label):
    """Verify an internal package folder exists, is not a symlink, and is a folder (§1)."""
    try:
        st = os.lstat(path)
    except OSError as exc:
        raise CheckerUsageError(f"{label} is missing or not a folder") from exc
    if stat.S_ISLNK(st.st_mode):
        raise CheckerUsageError(f"{label} must not be a symbolic link")
    if not stat.S_ISDIR(st.st_mode):
        raise CheckerUsageError(f"{label} is not a folder")


def read_package_regular_file(path, label):
    """Read an internal package regular file without following symlinks or opening special entries (§1)."""
    try:
        st = os.lstat(path)
    except OSError as exc:
        raise CheckerUsageError(f"{label} is missing or not a file") from exc
    if stat.S_ISLNK(st.st_mode):
        raise CheckerUsageError(f"{label} must not be a symbolic link")
    if not stat.S_ISREG(st.st_mode):
        raise CheckerUsageError(f"{label} is not a regular file")
    flags = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0)
    try:
        fd = os.open(path, flags)
    except OSError as exc:
        raise CheckerUsageError(f"cannot read {label}: {exc}") from exc
    try:
        f = os.fdopen(fd, "rb")
    except Exception:
        os.close(fd)
        raise
    try:
        with f:
            return f.read()
    except OSError as exc:
        raise CheckerUsageError(f"cannot read {label}: {exc}") from exc


def load_trusted_manifests(path):
    raw = read_file_bytes(path, "trusted-manifests file")
    try:
        text = raw.decode("utf-8", errors="strict")
    except UnicodeDecodeError as exc:
        raise CheckerUsageError("trusted-manifests file is not valid UTF-8") from exc

    trusted = {}
    if text == "":
        return trusted
    if not text.endswith("\n"):
        raise CheckerUsageError("trusted-manifests file must end with a line feed")

    lines = text[:-1].split("\n")
    for line in lines:
        m = TRUSTED_LINE_RE.fullmatch(line)
        if m is None or m.group(2) == "0000.json":
            raise CheckerUsageError("malformed line in trusted-manifests file")
        digest, fname = m.group(1), m.group(2)
        if fname in trusted:
            raise CheckerUsageError(f"duplicate filename in trusted-manifests file: {fname}")
        trusted[fname] = digest
    return trusted


def check_manifest_object(obj, release_num, rule):
    """Check manifest object rules M1..M7 (section 5, 6, 12)."""
    codes = set()

    # Required members and allowed member names
    if "release" not in obj:
        codes.add("M3")
    else:
        rel_val = obj["release"]
        if not is_strict_int(rel_val) or rel_val != release_num:
            codes.add("M1")

    valid_date = None
    if "date" not in obj:
        codes.add("M3")
    else:
        if is_valid_date(obj["date"]):
            valid_date = obj["date"]
        else:
            codes.add("M2")

    if rule == 1:
        if "rule" in obj:
            codes.add("M3")
    else:
        if "rule" not in obj:
            codes.add("M3")
        elif obj["rule"] != RULE2_STRING:
            codes.add("M4")

    if "items" not in obj:
        codes.add("M3")
    else:
        items = obj["items"]
        if type(items) is not list:
            codes.add("M7")
        else:
            if len(items) == 0:
                codes.add("M7")
            expected_item_keys = (
                {"key", "sha256"} if rule == 1 else {"key", "sha256", "sha3_512"}
            )
            seen_string_keys = set()
            for it in items:
                if type(it) is not dict:
                    codes.add("M5")
                    continue
                if "key" in it and type(it["key"]) is str:
                    k = it["key"]
                    if k in seen_string_keys:
                        codes.add("M6")
                    else:
                        seen_string_keys.add(k)
                if set(it.keys()) != expected_item_keys:
                    codes.add("M5")
                    continue
                if parse_catalogue_key(it["key"]) is None:
                    codes.add("M5")
                if not is_hex64(it["sha256"]):
                    codes.add("M5")
                if rule == 2 and not is_hex128(it["sha3_512"]):
                    codes.add("M5")

    # Check any extra members and *note members
    for member, val in obj.items():
        if member in ("release", "date", "items"):
            continue
        if member == "rule":
            # Already handled above (M3 under rule 1, M4 under rule 2).
            continue
        if member.endswith("note"):
            if type(val) is not str:
                codes.add("M3")
        else:
            codes.add("M3")

    return codes, valid_date


def check_approval_member(elem, expected_release, expected_date, expected_rule, expected_sha256, expected_sha3_512):
    """Check section 11.4 requirements for a record's top-level approval member."""
    if "approval" not in elem:
        return False
    appr = elem["approval"]
    if type(appr) is not dict:
        return False
    if set(appr.keys()) != {"release", "date", "rule", "sha256", "sha3_512"}:
        return False
    if not is_strict_int(appr["release"]) or appr["release"] != expected_release:
        return False
    if type(appr["date"]) is not str or appr["date"] != expected_date:
        return False
    if not is_strict_int(appr["rule"]) or appr["rule"] != expected_rule:
        return False
    if type(appr["sha256"]) is not str or appr["sha256"] != expected_sha256:
        return False
    if type(appr["sha3_512"]) is not str or appr["sha3_512"] != expected_sha3_512:
        return False
    return True


def check_release_summary(summary_obj, expected_releases, expected_items):
    """Check section 11.5 requirements for data/release.json."""
    if type(summary_obj) is not dict:
        return False
    if set(summary_obj.keys()) != {"format", "fingerprints", "releases", "items"}:
        return False
    if summary_obj["format"] != RELEASE_FORMAT:
        return False
    if type(summary_obj["fingerprints"]) is not str:
        return False

    releases = summary_obj["releases"]
    if type(releases) is not list or len(releases) != len(expected_releases):
        return False
    for actual, exp in zip(releases, expected_releases):
        if type(actual) is not dict:
            return False
        if set(actual.keys()) != {"release", "date", "rule", "manifest_sha256"}:
            return False
        if not is_strict_int(actual["release"]) or actual["release"] != exp["release"]:
            return False
        if type(actual["date"]) is not str or actual["date"] != exp["date"]:
            return False
        if not is_strict_int(actual["rule"]) or actual["rule"] != exp["rule"]:
            return False
        if type(actual["manifest_sha256"]) is not str or actual["manifest_sha256"] != exp["manifest_sha256"]:
            return False

    items = summary_obj["items"]
    if type(items) is not list or len(items) != len(expected_items):
        return False
    for actual, exp in zip(items, expected_items):
        if type(actual) is not dict:
            return False
        if set(actual.keys()) != {"key", "sha256", "sha3_512", "release", "date", "rule"}:
            return False
        if type(actual["key"]) is not str or actual["key"] != exp["key"]:
            return False
        if type(actual["sha256"]) is not str or actual["sha256"] != exp["sha256"]:
            return False
        if type(actual["sha3_512"]) is not str or actual["sha3_512"] != exp["sha3_512"]:
            return False
        if not is_strict_int(actual["release"]) or actual["release"] != exp["release"]:
            return False
        if type(actual["date"]) is not str or actual["date"] != exp["date"]:
            return False
        if not is_strict_int(actual["rule"]) or actual["rule"] != exp["rule"]:
            return False

    return True


def run_check(package_dir, expected_edition, trusted_manifests):
    # Pre-check package structure (exit status 2 on missing/unreadable/invalid core paths).
    # DIR itself may be reached through symbolic links (§1).
    if not os.path.isdir(package_dir):
        raise CheckerUsageError("package directory is missing or not a folder")

    docs_dir = os.path.join(package_dir, "docs")
    data_dir = os.path.join(package_dir, "data")
    releases_dir = os.path.join(package_dir, "releases")

    require_package_dir(docs_dir, "docs/")
    require_package_dir(data_dir, "data/")
    require_package_dir(releases_dir, "releases/")

    works_path = os.path.join(docs_dir, "works.json")
    release_summary_path = os.path.join(data_dir, "release.json")

    works_bytes = read_package_regular_file(works_path, "docs/works.json")
    release_summary_bytes = read_package_regular_file(release_summary_path, "data/release.json")

    releases_dir_b = os.fsencode(releases_dir)
    try:
        raw_entries = os.listdir(releases_dir_b)
    except OSError as exc:
        raise CheckerUsageError(f"cannot list releases/: {exc}") from exc

    # Validate UTF-8 entry names and sort by UTF-8 bytes.
    decoded_entries = []
    for raw_name in raw_entries:
        try:
            name = raw_name.decode("utf-8", errors="strict")
        except UnicodeDecodeError as exc:
            raise CheckerUsageError("entry name in releases/ is not valid UTF-8") from exc
        decoded_entries.append((raw_name, name))
    decoded_entries.sort(key=lambda pair: pair[0])

    # Stage 1: Each manifest
    manifests_report = []
    manifest_objs = {}      # release_num -> parsed manifest dict (when valid)
    manifest_dates = {}     # release_num -> valid date str (even if other codes exist)
    manifest_hashes = {}    # release_num -> file sha256
    present_files = set()   # names of regular files in releases/
    has_non_manifest_entry = False

    for raw_name, name in decoded_entries:
        entry_path_b = os.path.join(releases_dir_b, raw_name)
        try:
            st = os.lstat(entry_path_b)
        except OSError as exc:
            raise CheckerUsageError(f"cannot inspect releases/{name}: {exc}") from exc

        if stat.S_ISLNK(st.st_mode):
            raise CheckerUsageError(f"entry in releases/ must not be a symbolic link: {name}")

        if stat.S_ISDIR(st.st_mode):
            has_non_manifest_entry = True
            manifests_report.append({
                "file": name,
                "release": None,
                "rule": None,
                "sha256": None,
                "valid": False,
                "codes": [],
            })
            continue

        if not stat.S_ISREG(st.st_mode):
            raise CheckerUsageError(
                f"entry in releases/ is neither a regular file nor a folder: {name}"
            )

        data = read_package_regular_file(entry_path_b, f"releases/{name}")

        present_files.add(name)
        file_sha256 = hashlib.sha256(data).hexdigest()

        m = MANIFEST_NAME_RE.fullmatch(name)
        if m is None or name == "0000.json":
            has_non_manifest_entry = True
            manifests_report.append({
                "file": name,
                "release": None,
                "rule": None,
                "sha256": file_sha256,
                "valid": False,
                "codes": [],
            })
            continue

        release_num = int(m.group(1))
        rule = 1 if release_num <= 5 else 2
        codes = set()
        parsed_obj = None
        valid_date = None

        try:
            parsed = parse_strict_json(data)
        except StrictJsonError:
            codes.add("J1")
        else:
            if type(parsed) is not dict:
                codes.add("M3")
            else:
                obj_codes, valid_date = check_manifest_object(parsed, release_num, rule)
                codes.update(obj_codes)
                parsed_obj = parsed

        if name in trusted_manifests and trusted_manifests[name] != file_sha256:
            codes.add("M8")

        if valid_date is not None:
            manifest_dates[release_num] = valid_date
        manifest_hashes[release_num] = file_sha256

        is_valid = len(codes) == 0
        if is_valid and parsed_obj is not None:
            manifest_objs[release_num] = parsed_obj

        manifests_report.append({
            "file": name,
            "release": release_num,
            "rule": rule,
            "sha256": file_sha256,
            "valid": is_valid,
            "codes": sorted(codes),
        })

    # Stage 2: The set
    set_codes = set()
    manifest_nums = sorted(manifest_hashes.keys())
    highest_n = manifest_nums[-1] if manifest_nums else 0

    if has_non_manifest_entry or not manifest_nums or manifest_nums != list(range(1, highest_n + 1)):
        set_codes.add("S1")

    for num in manifest_nums:
        if (num - 1) in manifest_dates and num in manifest_dates:
            if manifest_dates[num] < manifest_dates[num - 1]:
                set_codes.add("S2")

    if highest_n != expected_edition or highest_n < 6:
        set_codes.add("S3")

    for trusted_name in trusted_manifests:
        if trusted_name not in present_files:
            set_codes.add("T1")

    all_manifests_valid = all(m["valid"] for m in manifests_report)
    stage2_clean = all_manifests_valid and len(set_codes) == 0

    # Stage 3: The catalogue
    summary_codes = set()

    works_strict = True
    works_val = None
    try:
        works_val = parse_strict_json(works_bytes)
    except StrictJsonError:
        works_strict = False
        summary_codes.add("J1")

    release_summary_strict = True
    release_summary_val = None
    try:
        release_summary_val = parse_strict_json(release_summary_bytes)
    except StrictJsonError:
        release_summary_strict = False
        summary_codes.add("J1")

    catalogue_read = False
    if works_strict:
        has_six_arrays = (
            type(works_val) is dict
            and all(
                g in works_val and type(works_val[g]) is list
                for g in CATALOGUE_GROUPS
            )
        )
        if not has_six_arrays or works_val.get("format") != WORKS_FORMAT:
            summary_codes.add("A2")
        if has_six_arrays:
            catalogue_read = True

    # Inspect catalogue elements if read.
    catalogue_elements = []  # list of dicts with internal metadata
    key_counts = {}
    if catalogue_read:
        for group in CATALOGUE_GROUPS:
            for idx, elem in enumerate(works_val[group]):
                key_str = elem["key"] if (type(elem) is dict and type(elem.get("key")) is str) else None
                if key_str is not None:
                    key_counts[key_str] = key_counts.get(key_str, 0) + 1
                catalogue_elements.append({
                    "group": group,
                    "index": idx,
                    "elem": elem,
                    "key": key_str,
                    "valid": False,
                    "approved": False,
                    "release": None,
                    "rule": None,
                    "date": None,
                    "published": False,
                    "sha256": None,
                    "sha3_512": None,
                    "pub_form": None,
                    "codes": set(),
                })

        for rec in catalogue_elements:
            if is_valid_record(rec["group"], rec["elem"], key_counts):
                rec["valid"] = True
                rec["pub_form"] = {k: v for k, v in rec["elem"].items() if k != "approval"}
            else:
                rec["codes"].add("R1")

    # Stage 4: The migration and continuity
    stage4_ran = False
    stage4_clean = False
    if stage2_clean:
        stage4_ran = True
        stage4_codes = set()

        # Migration check at release 6 (§8)
        latest_1_to_5 = {}
        for r in range(1, 6):
            for it in manifest_objs[r]["items"]:
                latest_1_to_5[it["key"]] = it["sha256"]

        m6_map = {it["key"]: it["sha256"] for it in manifest_objs[6]["items"]}

        if set(m6_map.keys()) != set(latest_1_to_5.keys()):
            stage4_codes.add("G1")

        for k in set(m6_map.keys()) & set(latest_1_to_5.keys()):
            if m6_map[k] != latest_1_to_5[k]:
                stage4_codes.add("G2")
                break

        # Continuity check K1 (only when catalogue was read)
        if catalogue_read:
            all_manifest_keys = set()
            for r in range(1, highest_n + 1):
                for it in manifest_objs[r]["items"]:
                    all_manifest_keys.add(it["key"])
            catalogue_keys = set(key_counts.keys())
            if not all_manifest_keys.issubset(catalogue_keys):
                stage4_codes.add("K1")

        set_codes.update(stage4_codes)
        stage4_clean = len(stage4_codes) == 0

    # Stage 5: Approval and publication
    stage5_ran = False
    if stage4_ran and stage4_clean and catalogue_read:
        stage5_ran = True

        # Highest-numbered manifest naming each key
        latest_manifest_for_key = {}  # key -> (release_num, date, rule, sha256, sha3_512)
        for r in range(1, highest_n + 1):
            mobj = manifest_objs[r]
            m_rule = 1 if r <= 5 else 2
            m_date = mobj["date"]
            for it in mobj["items"]:
                latest_manifest_for_key[it["key"]] = (
                    r,
                    m_date,
                    m_rule,
                    it["sha256"],
                    it.get("sha3_512"),
                )

        approved_by_key = {}
        for rec in catalogue_elements:
            if not rec["valid"]:
                continue
            k = rec["key"]
            if k not in latest_manifest_for_key:
                rec["codes"].add("R2")
                continue

            m_rel, m_date, m_rule, m_sha256, m_sha3_512 = latest_manifest_for_key[k]
            cbytes = canonical_bytes(rec["pub_form"])
            rec_sha256 = hashlib.sha256(cbytes).hexdigest()
            rec_sha3_512 = hashlib.sha3_512(cbytes).hexdigest()
            rec["sha256"] = rec_sha256
            rec["sha3_512"] = rec_sha3_512

            if m_sha256 != rec_sha256 or m_sha3_512 != rec_sha3_512:
                rec["codes"].add("R3")
                continue

            rec["approved"] = True
            rec["release"] = m_rel
            rec["rule"] = m_rule
            rec["date"] = m_date
            approved_by_key[k] = rec

            if not check_approval_member(
                rec["elem"], m_rel, m_date, m_rule, rec_sha256, rec_sha3_512
            ):
                rec["codes"].add("A1")

        # Compute published set in rounds (§10)
        refs_by_key = {
            k: record_references(rec["group"], rec["pub_form"])
            for k, rec in approved_by_key.items()
        }
        published_set = set()
        while True:
            added = False
            for k, refs in refs_by_key.items():
                if k not in published_set and refs.issubset(published_set):
                    published_set.add(k)
                    added = True
            if not added:
                break

        for k, rec in approved_by_key.items():
            if k in published_set:
                rec["published"] = True
            else:
                rec["published"] = False
                rec["codes"].add("R4")
    else:
        # Stage 5 did not run: every valid record gets U1.
        for rec in catalogue_elements:
            if rec["valid"]:
                rec["codes"].add("U1")

    # Stage 6: The summary
    all_records_valid_and_approved = (
        stage5_ran and all(rec["valid"] and rec["approved"] for rec in catalogue_elements)
    )
    stage6_ran = False
    if stage5_ran and all_records_valid_and_approved and release_summary_strict:
        stage6_ran = True
        expected_releases = [
            {
                "release": r,
                "date": manifest_objs[r]["date"],
                "rule": 1 if r <= 5 else 2,
                "manifest_sha256": manifest_hashes[r],
            }
            for r in range(1, highest_n + 1)
        ]
        expected_items = [
            {
                "key": rec["key"],
                "sha256": rec["sha256"],
                "sha3_512": rec["sha3_512"],
                "release": rec["release"],
                "date": rec["date"],
                "rule": rec["rule"],
            }
            for rec in sorted(catalogue_elements, key=lambda r: r["key"].encode("utf-8"))
        ]
        if not check_release_summary(release_summary_val, expected_releases, expected_items):
            summary_codes.add("A3")
    elif not stage6_ran and release_summary_strict:
        summary_codes.add("U1")

    # Assemble report
    sorted_set_codes = sorted(set_codes)
    sorted_summary_codes = sorted(summary_codes)
    records_report = [
        {
            "group": rec["group"],
            "index": rec["index"],
            "key": rec["key"],
            "approved": rec["approved"],
            "release": rec["release"],
            "rule": rec["rule"],
            "published": rec["published"],
            "codes": sorted(rec["codes"]),
        }
        for rec in catalogue_elements
    ]

    set_valid = all_manifests_valid and len(sorted_set_codes) == 0
    summary_valid = len(sorted_summary_codes) == 0

    any_code = (
        any(len(m["codes"]) > 0 for m in manifests_report)
        or len(sorted_set_codes) > 0
        or any(len(r["codes"]) > 0 for r in records_report)
        or len(sorted_summary_codes) > 0
    )

    result = "fail" if any_code else "pass"

    report = {
        "rules": 2,
        "expected_edition": expected_edition,
        "result": result,
        "manifests": manifests_report,
        "set": {
            "valid": set_valid,
            "codes": sorted_set_codes,
        },
        "records": records_report,
        "summary": {
            "valid": summary_valid,
            "codes": sorted_summary_codes,
        },
    }
    return report


def emit_stdout_json(obj):
    data = (dump_report_json(obj) + "\n").encode("utf-8")
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()


def emit_stderr(msg):
    sys.stderr.buffer.write((msg + "\n").encode("utf-8"))
    sys.stderr.buffer.flush()


def main(argv=None):
    if argv is None:
        argv = sys.argv[1:]
    try:
        package_dir, expected_edition, trusted_path = parse_args(argv)
        trusted = load_trusted_manifests(trusted_path) if trusted_path is not None else {}
        report = run_check(package_dir, expected_edition, trusted)
    except CheckerUsageError as exc:
        err_report = {"rules": 2, "result": "error", "error": str(exc)}
        emit_stdout_json(err_report)
        emit_stderr(f"error: {exc}")
        return 2
    except Exception as exc:
        err_report = {"rules": 2, "result": "error", "error": f"internal error: {exc}"}
        emit_stdout_json(err_report)
        emit_stderr(f"internal error: {exc}")
        return 2

    emit_stdout_json(report)
    if report["result"] == "pass":
        emit_stderr(
            f"pass: edition {report['expected_edition']} "
            f"({len(report['manifests'])} manifests, {len(report['records'])} records)"
        )
        return 0

    all_codes = sorted(
        {c for m in report["manifests"] for c in m["codes"]}
        | set(report["set"]["codes"])
        | {c for r in report["records"] for c in r["codes"]}
        | set(report["summary"]["codes"])
    )
    emit_stderr(
        f"fail: edition {report['expected_edition']} (codes: {', '.join(all_codes)})"
    )
    return 1


if __name__ == "__main__":
    sys.exit(main())
