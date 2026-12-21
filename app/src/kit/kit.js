// Copied from the Provisions design system. Change it there, then copy it here.
import * as R from 'react';

const h = R.createElement;
function cx() { return Array.prototype.filter.call(arguments, Boolean).join(' '); }
function useVal(v, d, f) { var s = R.useState(d); return [v === undefined ? s[0] : v, function (n) { s[1](n); if (f) f(n); }]; }
var P = {
  back: 'M12.5 4L6.5 10l6 6', undo: 'M7.5 3.5L3.5 7.5l4 4M4 7.5h8a4.5 4.5 0 010 9H8', redo: 'M12.5 3.5l4 4-4 4M16 7.5H8a4.5 4.5 0 000 9h4',
  show: 'M2 10s3-5 8-5 8 5 8 5-3 5-8 5-8-5-8-5zM10 8.6v2.8', hide: 'M2 10s3-5 8-5 8 5 8 5-3 5-8 5-8-5-8-5zM4 17L16 3',
  image: 'M2.5 4h15v12h-15zM3 14.5l4.5-5 3.5 3.5 2.5-2.5 3.5 3.5M13 7.5h.1', text: 'M4 7V4h12v3M10 4v12M7.5 16h5', plus: 'M10 3.5v13M3.5 10h13',
  search: 'M12.5 12.5L17.5 17.5M8.5 14a5.5 5.5 0 100-11 5.5 5.5 0 000 11z', lock: 'M4.5 9h11v8h-11zM7 9V6a3 3 0 016 0v3', down: 'M4 7.5l6 6 6-6',
  check: 'M3.5 10.5l4.5 4.5 9-10', warn: 'M10 2.5L18.5 17h-17zM10 8v4M10 14.4v.2', error: 'M4.5 4.5l11 11M15.5 4.5l-11 11', play: 'M6 3.5l10.5 6.5L6 16.5z', folder: 'M2.5 4.5h5l2 2.5h8v9h-15z'
};
function Icon(p) {
  var s = p.size || 20;
  return h('svg', { className: 'hk-icon', width: s, height: s, viewBox: '0 0 20 20', fill: p.name === 'play' ? 'currentColor' : 'none', stroke: 'currentColor', strokeWidth: 2.4, strokeLinejoin: 'miter', role: p.label ? 'img' : undefined, 'aria-label': p.label, 'aria-hidden': p.label ? undefined : true }, h('path', { d: P[p.name] || '' }));
}
function Button(p) {
  var k = p.kind || 'tan';
  if (k === 'link') return h('button', { type: 'button', className: 'hk-link', onClick: p.onClick, disabled: p.disabled }, p.children);
  return h('button', { type: 'button', className: cx('hk-btn', k, p.wide && 'wide', p.align === 'left' && 'left'), onClick: p.onClick, disabled: p.disabled }, p.icon && h(Icon, { name: p.icon }), h('span', null, p.children));
}
function IconButton(p) { return h('button', { type: 'button', className: cx('hk-ib', p.bare && 'bare'), 'aria-label': p.label, title: p.label, onClick: p.onClick, disabled: p.disabled }, h(Icon, { name: p.icon })); }
function Tabs(p) {
  var v = useVal(p.value, p.defaultValue || p.items[0], p.onChange), ref = R.useRef(null);
  function key(e) {
    var d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0; if (!d) return; e.preventDefault();
    var i = (p.items.indexOf(v[0]) + d + p.items.length) % p.items.length; v[1](p.items[i]); ref.current.children[i].focus();
  }
  return h('div', { className: 'hk-tabs', role: 'tablist', 'aria-label': p.label, ref: ref, onKeyDown: key }, p.items.map(function (t) { var on = t === v[0]; return h('button', { key: t, type: 'button', role: 'tab', 'aria-selected': on, tabIndex: on ? 0 : -1, onClick: function () { v[1](t); } }, t); }));
}
function Segmented(p) {
  var v = useVal(p.value, p.defaultValue || p.items[0], p.onChange);
  return h('div', { className: 'hk-seg', role: 'group', 'aria-label': p.label, style: p.wide ? { display: 'flex' } : null }, p.items.map(function (t) { return h('button', { key: t, type: 'button', 'aria-pressed': t === v[0], onClick: function () { v[1](t); } }, t); }));
}
function Panel(p) { return h('section', { className: 'hk-panel', style: p.style }, p.title && h('h2', { className: 'hk-caps' }, p.title), p.children); }
function Advanced(p) {
  var v = useVal(p.open, !!p.defaultOpen, p.onToggle);
  return h('div', { className: 'hk-adv' }, h('button', { type: 'button', 'aria-expanded': v[0], onClick: function () { v[1](!v[0]); } }, p.label || 'Advanced', h(Icon, { name: 'down', size: 18 })), v[0] && h('div', null, p.children));
}
function Field(p) { return h('label', { className: 'hk-field' }, p.label && h('span', null, p.label, p.value2 && h('i', null, p.value2)), p.children, p.hint && h('small', null, p.hint)); }
function TextField(p) { return h(Field, p, h('input', { className: 'hk-input', type: 'text', placeholder: p.placeholder, value: p.value, defaultValue: p.defaultValue, onChange: p.onChange && function (e) { p.onChange(e.target.value); } })); }
function Select(p) { return h(Field, p, h('span', { className: 'hk-select', style: {} }, h('select', { value: p.value, defaultValue: p.defaultValue, 'aria-label': p.label ? undefined : p.ariaLabel, onChange: p.onChange && function (e) { p.onChange(e.target.value); } }, p.options.map(function (o) { return h('option', { key: o }, o); })))); }
function Checkbox(p) { return h('label', { className: 'hk-check' }, h('input', { type: 'checkbox', checked: p.checked, defaultChecked: p.defaultChecked, onChange: function (e) { if (p.onChange) p.onChange(e.target.checked); } }), p.label); }
function Slider(p) {
  var v = useVal(p.value, p.defaultValue === undefined ? 100 : p.defaultValue, p.onChange);
  return h(Field, { label: p.label, value2: v[0] + (p.unit || ''), hint: p.hint }, h('input', { className: 'hk-range', type: 'range', min: p.min || 0, max: p.max || 100, step: p.step || 1, value: v[0], onChange: function (e) { v[1](+e.target.value); } }));
}
var AN = ['top left', 'top centre', 'top right', 'middle left', 'centre', 'middle right', 'bottom left', 'bottom centre', 'bottom right'];
function AnchorPad(p) {
  var v = useVal(p.value, p.defaultValue || 'bottom centre', p.onChange);
  return h('div', { style: { display: 'flex', alignItems: 'center', gap: 16 } },
    h('div', { className: 'hk-pad', role: 'group', 'aria-label': 'Sticks to' }, AN.map(function (a) { return h('button', { key: a, type: 'button', 'aria-label': 'Stick to the ' + a, 'aria-pressed': a === v[0], onClick: function () { v[1](a); } }); })),
    h('div', null, h('div', { className: 'hk-name' }, 'Sticks to the ' + v[0]), h('div', { style: { fontSize: 12, color: 'var(--text-muted)' } }, 'on every screen shape')));
}
function Swatches(p) {
  var v = useVal(p.value, p.defaultValue || p.colors[0].hex, p.onChange);
  return h('div', { className: 'hk-sw', role: 'group', 'aria-label': p.label || 'Colour' }, p.colors.map(function (c) { return h('button', { key: c.hex, type: 'button', 'aria-label': c.name, title: c.name, 'aria-pressed': c.hex === v[0], style: { background: c.hex }, onClick: function () { v[1](c.hex); } }); }));
}
function ElementRow(p) {
  var v = useVal(p.visible, p.defaultVisible !== false, p.onVisible);
  return h('div', { className: cx('hk-row', p.selected && 'on', !v[0] && 'off') }, h('button', { type: 'button', 'aria-pressed': !!p.selected, onClick: p.onSelect }, p.name, p.note && h('small', null, p.note)),
    p.locked
      ? h('span', { className: 'lock', title: p.lockNote || 'Can’t be changed', role: 'img', 'aria-label': p.lockNote || 'Can’t be changed' }, h(Icon, { name: 'lock', size: 16 }))
      : h('button', { type: 'button', 'aria-label': (v[0] ? 'Hide ' : 'Show ') + p.name, onClick: function () { v[1](!v[0]); } }, h(Icon, { name: v[0] ? 'show' : 'hide', size: 18 })));
}
function ImageSlot(p) {
  return h('button', { type: 'button', className: cx('hk-slot', p.add && 'add'), 'aria-pressed': p.add ? undefined : !!p.selected, onClick: p.onClick }, h('span', { className: 'pic' }, p.src ? h('img', { src: p.src, alt: '', style: { maxWidth: 92, maxHeight: 60 } }) : p.children || h(Icon, { name: p.add ? 'plus' : 'image', size: 26 })), h('span', { className: 'nm' }, p.name), p.tag && h('span', { className: 'tag' }, p.tag));
}
function RatioPreview(p) {
  var a = p.ratio.split(':');
  return h('button', { type: 'button', className: 'hk-ratio', 'aria-pressed': !!p.selected, onClick: p.onClick, style: { width: Math.round((p.tall || 96) * a[0] / a[1]) } },
    h('span', { className: 'scr', style: p.tall ? { height: p.tall } : undefined }, p.children || (p.boxes || []).map(function (b, i) { return h('i', { key: i, style: { left: b[0] + '%', top: b[1] + '%', width: b[2] + '%', height: b[3] + '%' } }); })),
    h('span', { style: { minWidth: 0 } }, h('b', null, p.ratio), h('br'), h('small', { className: p.problem ? 'bad' : '', title: p.problem || undefined }, p.problem || p.note || 'Looks good')));
}
function SelectionFrame(p) {
  var b = p.box, a = (p.anchor || 'bottom centre'), L = a.indexOf('left') >= 0 ? 0 : a.indexOf('right') >= 0 ? 100 : 50, T = a.indexOf('top') === 0 ? 0 : a.indexOf('bottom') === 0 ? 100 : 50;
  var r = b[0] + b[2], d = b[1] + b[3], ex = Math.min(Math.max(L, b[0]), r), ey = Math.min(Math.max(T, b[1]), d), mx = b[0] + b[2] / 2, my = b[1] + b[3] / 2;
  function pc(n) { return n + '%'; }
  return h(R.Fragment, null, !p.locked && h('span', { className: 'hk-gl x', style: { left: pc(Math.min(L, ex)), width: pc(Math.abs(L - ex)), top: pc(my) } }), !p.locked && h('span', { className: 'hk-gl y', style: { top: pc(Math.min(T, ey)), height: pc(Math.abs(T - ey)), left: pc(mx) } }),
    p.snapX !== undefined && h('span', { className: 'hk-gl sy', style: { left: pc(p.snapX), top: 0, bottom: 0 } }), p.snapY !== undefined && h('span', { className: 'hk-gl sx', style: { top: pc(p.snapY), left: 0, right: 0 } }),
    h('span', { className: 'hk-sel', style: { left: pc(b[0]), top: pc(b[1]), width: pc(b[2]), height: pc(b[3]) } }, !p.locked && h('span', { className: 'grip' })));
}
function Notice(p) { var k = p.kind || 'warn'; return h('div', { className: 'hk-note ' + k, role: k === 'error' ? 'alert' : undefined }, h(Icon, { name: { ok: 'check', lock: 'lock' }[k] || k }), h('div', null, h('b', null, p.title), p.children && h('p', null, p.children))); }

export { Button, IconButton, Icon, Tabs, Segmented, Panel, Advanced, TextField, Select, Checkbox, Slider, AnchorPad, Swatches, ElementRow, ImageSlot, RatioPreview, SelectionFrame, Notice };
