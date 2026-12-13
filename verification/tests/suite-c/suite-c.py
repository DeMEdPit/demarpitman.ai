#!/usr/bin/env python3
# SPDX-License-Identifier: CC0-1.0
"""SITE-COORD/03 challenges under frozen approval rules draft 2.2.
Written after initial A/B cross-testing. No checker imported or executed.
All judgments are stated per case; helpers only serialize/hash/fill mechanical fields.
Usage: python3 -I suite-c.py OUTDIR
"""
import hashlib,json,pathlib,sys,copy
P=pathlib.Path
GROUPS=('sections','vocabulary','collections','works','events','relations')
DATE='2026-12-12'
MARK='sha256 and sha3-512'
FORMAT='demarpitman.ai works.json, version 4'
SUMMARY='demarpitman.ai public release manifest, version 3'
AUTHOR='SITE-COORD/03 (Architecture & Assurance, OpenAI GPT-6.2, exact build unconfirmed)'
CONTRACT='503d6cab7ea8c7072ad4146e1715b45dcfb24a450d9c99bfe8c6fd22b990670d'

def dump(o):return (json.dumps(o,ensure_ascii=False,indent=1)+'\n').encode('utf-8')
def sha(b):return hashlib.sha256(b).hexdigest()
def canon(r):return json.dumps(r,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode('utf-8')
def fingerprint(r):
 b=canon(r);return {'sha256':sha(b),'sha3_512':hashlib.sha3_512(b).hexdigest()}
def item(r,n):
 h=fingerprint(r);return {'key':r['key'],'sha256':h['sha256'],**({'sha3_512':h['sha3_512']} if n>=6 else {})}
def manifest(n,forms,date=DATE):return {'release':n,'date':date,**({'rule':MARK} if n>=6 else {}),'items':[item(r,n) for r in forms]}
def ap(r,n=6,date=DATE):return {'release':n,'date':date,'rule':2,**fingerprint(r)}
def section(text='unchanged'):
 return {'key':'section:signal','text':text,'nested':{'approval':{'rule':1,'text':'part of published content'}}}

def make(forms_by_group,*,latest=None,history=None,edition=6):
 """Mechanical writer. Author supplies historical and latest records and numbers."""
 forms=[r for g in GROUPS for r in forms_by_group.get(g,[])]
 if latest is None:latest={r['key']:6 for r in forms}
 if history is None:history={n:manifest(n,forms) for n in range(1,7)}
 fs={f'releases/{n:04}.json':dump(m) for n,m in history.items()}
 w={'format':FORMAT,**{g:[{**r,'approval':ap(r,latest[r['key']],history[latest[r['key']]]['date'])} for r in forms_by_group.get(g,[])] for g in GROUPS}}
 s={'format':SUMMARY,'fingerprints':'synthetic assurance case','releases':[{'release':n,'date':m['date'],'rule':1 if n<6 else 2,'manifest_sha256':sha(fs[f'releases/{n:04}.json'])} for n,m in sorted(history.items())],'items':sorted([{'key':r['key'],**ap(r,latest[r['key']],history[latest[r['key']]]['date'])} for r in forms],key=lambda i:i['key'].encode())}
 fs['docs/works.json']=dump(w);fs['data/release.json']=dump(s)
 return fs,w,s

def report(fs,w,*,edition,manifest_codes,set_codes,set_valid,record_judgments,summary_codes,summary_valid,result):
 """Mechanical fields only. Every judgment explicitly supplied by the author."""
 mr=[]
 for path,b in sorted(fs.items()):
  if path.startswith('releases/'):
   fn=path.split('/')[-1];n=int(fn[:4]);c=manifest_codes.get(n,[])
   mr.append({'file':fn,'release':n,'rule':1 if n<6 else 2,'sha256':sha(b),'valid':not c,'codes':c})
 rr=[]
 for g in GROUPS:
  for i,r in enumerate(w[g]):
   approved,release,rule,published,codes=record_judgments[(g,i)]
   rr.append({'group':g,'index':i,'key':r['key'] if isinstance(r,dict) and isinstance(r.get('key'),str) else None,'approved':approved,'release':release,'rule':rule,'published':published,'codes':codes})
 return {'rules':2,'expected_edition':edition,'result':result,'manifests':mr,'set':{'valid':set_valid,'codes':set_codes},'records':rr,'summary':{'valid':summary_valid,'codes':summary_codes}}

CASES=[]
P6=(True,6,2,True,[]);P7=(True,7,2,True,[]);U=(False,None,None,False,['U1']);R3=(False,None,None,False,['R3']);R1=(False,None,None,False,['R1'])
def register(cid,desc,fs,w,*,edition=6,mc=None,sc=None,sv=True,rj,sm=None,smv=True,result,exit,trust=None,canonical=None):
 rep=report(fs,w,edition=edition,manifest_codes=mc or {},set_codes=sc or [],set_valid=sv,record_judgments=rj,summary_codes=sm or [],summary_valid=smv,result=result)
 args=['--package','{package}','--edition',str(edition)]
 if trust is not None:args+=['--trusted-manifests','{trusted}']
 cj={'id':cid,'suite':'C','author':AUTHOR,'description':desc,'args':args,'expect':{'exit':exit,'report':rep}}
 if canonical is not None:cj['canonical']=canonical
 CASES.append((cid,fs,cj,trust))

# 1. Positive control. Nested approval must remain in published form; only outer approval removed.
base=section();fs,w,s=make({'sections':[base]})
register('c-01-nested-approval-positive','A nested approval object is ordinary approved content; the outer approval alone is excluded from canonical bytes.',fs,w,rj={('sections',0):P6},result='pass',exit=0,canonical={'sections/0':{'hex':canon(base).hex(),**fingerprint(base)}})
# 2. Metamorphic mutation: change nested approval only, retaining all commitments.
f2=copy.deepcopy(fs);w2=copy.deepcopy(w);w2['sections'][0]['nested']['approval']['rule']=2;f2['docs/works.json']=dump(w2)
register('c-02-nested-approval-mutation','Change only the nested approval.rule value. It is committed content. Latest manifest mismatches (R3), summary not evaluated (U1).',f2,w2,rj={('sections',0):R3},sm=['U1'],smv=False,result='fail',exit=1)
# 3. Escape-equivalent duplicate object member names. Strict JSON fails even if values agree.
f3=copy.deepcopy(fs);f3['docs/works.json']=f3['docs/works.json'].replace(b'"key": "section:signal"',b'"key": "section:signal", "\\u006bey": "section:signal"',1)
register('c-03-escaped-duplicate-key','Decoded object names key and \\u006bey are identical. Reject works JSON, no records evaluated, summary J1 plus U1.',f3,{g:[] for g in GROUPS},rj={},sm=['J1','U1'],smv=False,result='fail',exit=1)
# 4. Compound staged defects: valid commitment but unmet dependency, wrong claimed approval, wrong format and summary.
wr={'key':'work:signal','id':'signal','collections':[],'kind':'software'};f4,w4,s4=make({'works':[wr]});w4['format']='demarpitman.ai works.json, version 3';w4['works'][0]['approval']['rule']=1;s4['fingerprints']=False;f4['docs/works.json']=dump(w4);f4['data/release.json']=dump(s4)
register('c-04-compound-stage-six','Valid approved work lacks its work-kind term. Claim is wrong too (A1,R4); works format A2, summary fingerprint type A3. Stage 6 still runs because valid and approved.',f4,w4,rj={('works',0):(True,6,2,False,['A1','R4'])},sm=['A2','A3'],smv=False,result='fail',exit=1)
# 5. Huge integer token is syntactically JSON, but not a permitted signed-64-bit integer.
f5=copy.deepcopy(fs);f5['docs/works.json']=f5['docs/works.json'].replace(b'"text": "unchanged"',b'"text": '+b'9'*5000,1)
register('c-05-huge-integer','A 5000-digit number token is strict JSON but outside the published-form integer domain. R1, not J1; continuity sees the same key. Summary U1.',f5,w,rj={('sections',0):R1},sm=['U1'],smv=False,result='fail',exit=1)
# 6. Simultaneous manifest errors; date comparison not suppressed by unrelated JSON or set failure.
f6=copy.deepcopy(fs);f6['releases/0001.json']=b'{bad json}\n';m2=manifest(2,[base],date='2026-12-12');m3=manifest(3,[base],date='2026-12-11');f6['releases/0002.json']=dump(m2);f6['releases/0003.json']=dump(m3);m6=manifest(6,[base]);m6['release']=True;m6['date']='0000-01-01';m6['rule']='wrong';m6['extra']=0;m6['items']=[{'key':'bad'},{'key':'bad'}];f6['releases/0006.json']=dump(m6)
trust=('0'*64+'  0001.json\n'+'0'*64+'  0006.json\n'+'0'*64+'  0007.json\n').encode()
register('c-06-overlapping-manifest-defects','Manifest 1 invalid JSON plus pin mismatch; manifest 6 has seven independent failures; valid dates 2 and 3 are reversed despite other failures; pin for 7 absent. No approval from an invalid set.',f6,w,mc={1:['J1','M8'],6:['M1','M2','M3','M4','M5','M6','M8']},sc=['S2','T1'],sv=False,rj={('sections',0):U},sm=['U1'],smv=False,result='fail',exit=1,trust=trust)
# 7. The old edition-6 SHA3 value is bad, but current edition 7 now approves changed content.
# Rule 8 checks legacy SHA256 only, and Rule 9 latest naming manifest only. Historical bytes unavailable.
changed=section('new edition');hist={n:manifest(n,[base]) for n in range(1,7)};hist[6]['items'][0]['sha3_512']='0'*128;hist[7]=manifest(7,[changed]);f7,w7,s7=make({'sections':[changed]},latest={changed['key']:7},history=hist,edition=7)
register('c-07-superseded-historical-sha3','Edition 7 is valid relative to the supplied manifests: migration legacy SHA256 matches, latest rule-2 commitment matches current content. An uncheckable superseded SHA3 value is not validated by this current-package contract.',f7,w7,edition=7,rj={('sections',0):P7},result='pass',exit=0)
# 8. Coordinated rewrite passes unpinned; the rules do not authenticate the whole package.
rewrite=section('coordinated replacement');f8,w8,s8=make({'sections':[rewrite]})
register('c-08-coherent-unpinned-replacement','Every manifest, current record and summary is changed consistently. Without an independent pin the approval contract accepts, as its limits expressly state.',f8,w8,rj={('sections',0):P6},result='pass',exit=0)
# 9. Same coherent replacement but independently preserved prior manifest pin.
register('c-09-coherent-replacement-pinned','Same inputs as c-08, with original manifest 1 pin. M8; no effective approvals, U1. A trusted external commitment detects the coherent rewrite.',f8,w8,mc={1:['M8']},sv=False,rj={('sections',0):U},sm=['U1'],smv=False,result='fail',exit=1,trust=(sha(fs['releases/0001.json'])+'  0001.json\n').encode())

def main():
 if len(sys.argv)!=2:raise SystemExit('usage: python3 -I suite-c.py OUTDIR')
 root=P(sys.argv[1]);root.mkdir(parents=True,exist_ok=True)
 if any(root.iterdir()):raise SystemExit('OUTDIR must be empty')
 written={}
 for cid,fs,cj,trust in CASES:
  for rel,b in fs.items():written[f'{cid}/package/{rel}']=b
  written[f'{cid}/case.json']=dump(cj)
  if trust is not None:written[f'{cid}/trusted.txt']=trust
 for rel,b in sorted(written.items(),key=lambda x:x[0].encode()):
  p=root/rel;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(b)
 inv=''.join(f'{sha(b)}  {rel}\n' for rel,b in sorted(written.items(),key=lambda x:x[0].encode())).encode()
 (root/'SHA256SUMS').write_bytes(inv)
 print(f'{len(CASES)} cases, {len(written)} files, inventory {sha(inv)}')
if __name__=='__main__':main()
