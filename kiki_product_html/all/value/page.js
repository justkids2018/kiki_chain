const gallery = document.querySelector('.gallery');
const track = gallery.querySelector('.gallery-track');
const slides = [...track.querySelectorAll('.gallery-slide')];
const choices = [...gallery.querySelectorAll('.choices button')];
const prev = gallery.querySelector('.gallery-prev');
const next = gallery.querySelector('.gallery-next');
const modal = document.querySelector('dialog');
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
let current = 0;
const center = slide => slide.offsetLeft + slide.offsetWidth / 2;
function moveTo(index, behavior = reducedMotion.matches ? 'instant' : 'smooth') {
  if (index < 0 || index >= slides.length) return;
  track.scrollTo({left: center(slides[index]) - track.clientWidth / 2, behavior});
}
track.addEventListener('scroll', () => {
  const midpoint = track.scrollLeft + track.clientWidth / 2;
  const index = slides.reduce((nearest, slide, i) =>
    Math.abs(center(slide) - midpoint) < Math.abs(center(slides[nearest]) - midpoint) ? i : nearest, 0);
  if (index === current) return;
  current = index;
  slides.forEach((slide, i) => {
    const active = i === current;
    const button = slide.querySelector('button');
    slide.classList.toggle('is-current', active);
    slide.classList.toggle('is-neighbor', Math.abs(i - current) === 1);
    button.tabIndex = active ? 0 : -1;
    button.setAttribute('aria-label', (active ? '放大截图：' : '查看截图：') + choices[i].textContent.trim());
    choices[i].setAttribute('aria-pressed', String(active));
  });
  prev.setAttribute('aria-disabled', String(current === 0));
  next.setAttribute('aria-disabled', String(current === slides.length - 1));
  gallery.querySelector('#shot-title').textContent = choices[current].textContent.trim();
  gallery.querySelector('#shot-count').textContent = `${current + 1} / ${slides.length}`;
  gallery.querySelector('#caption').textContent = choices[current].dataset.info;
}, {passive: true});
choices.forEach((button, index) => button.onclick = () => moveTo(index));
prev.onclick = () => moveTo(current - 1);
next.onclick = () => moveTo(current + 1);
gallery.addEventListener('keydown', event => {
  if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
  event.preventDefault();
  moveTo(current + (event.key === 'ArrowLeft' ? -1 : 1));
});
slides.forEach((slide, index) => {
  slide.querySelector('button').onclick = () => {
    if (current !== index) return moveTo(index);
    const shot = slide.querySelector('img');
    const img = modal.querySelector('img');
    img.src = shot.src;
    img.alt = shot.alt;
    modal.showModal();
    modal.scrollTo(0, 0);
  };
});
modal.onclick = e => { if (e.target.tagName !== 'IMG') modal.close(); };
if (location.pathname.startsWith('/all/value/') && location.protocol !== 'file:') {
  document.querySelector('#back').href = '/';
}
fetch('https://img.keepthinking.me/download/value/release-manifest.json')
  .then(response => response.json())
  .then(({version}) => {
    if (/^\d+\.\d+\.\d+$/.test(version)) {
      document.querySelector('#version').textContent = '当前版本 v' + version + ' · 桌面版';
    }
  }).catch(() => {}); // Keep the stable download links when metadata is unavailable.

function bindSelection(selector, render) {
  const buttons = document.querySelectorAll(selector);
  function activate(current) {
    buttons.forEach(button => button.setAttribute('aria-pressed', String(button === current)));
    render(current);
  }
  buttons.forEach(button => button.addEventListener('click', () => activate(button)));
  activate(buttons[0]);
}
bindSelection('.masters button', button => {
  const name = button.querySelector('svg').nextSibling.textContent.trim();
  const idea = button.querySelector('small').textContent;
  const {principle, question, evidence} = button.dataset;
  document.querySelector('#masterHint').textContent = principle + '　' + question;
  document.querySelector('#angle').textContent = name + ' · ' + idea;
  document.querySelector('#principle').textContent = principle;
  document.querySelector('#focus').textContent = 'AI 追问 · ' + name + '视角';
  document.querySelector('#question').textContent = question;
  document.querySelector('#evidence').textContent = evidence;
});
document.querySelector('.hero-shot').onclick = () => moveTo(choices.findIndex(button => button.dataset.image === 'analysis'), 'instant');

bindSelection('.steps button', button => {
  document.querySelector('#stage').textContent = button.dataset.title;
  document.querySelector('#decision').textContent = button.dataset.text;
});
