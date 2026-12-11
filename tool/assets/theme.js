// Runs before the page draws, so a remembered theme shows without a flash.
// With no remembered choice, the page is dark (decision 0062). Marking the
// page as scripted here, before it draws, lets the sun and the moon above
// the name take their place at once, so nothing moves when they appear.
// The visitor's own choice to turn motion off (decision 0043) is applied the
// same way, before anything can move.
document.documentElement.classList.add('js');
try {
  var t = localStorage.getItem('theme');
  if (t === 'dark' || t === 'light') document.documentElement.setAttribute('data-theme', t);
  if (localStorage.getItem('motion') === 'off') document.documentElement.setAttribute('data-motion', 'off');
} catch (e) {}
