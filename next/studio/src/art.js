// All illustrations are local. Catalog thumbnails are type markers, never asset proofs.
const glyphs={
  world:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2c6 5 6 15 0 20-6-5-6-15 0-20',
  guide:'M12 6C9 4 6 4 2 5v14c4-1 7-1 10 1 3-2 6-2 10-1V5c-4-1-7-1-10 1v14M6 9h2m-2 4h2m8-4h2m-2 4h2',
  eye:'M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7 M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
  redo:'M20 5v6h-6 M20 11l-5-5 M20 11H10a6 6 0 0 0-6 6v2',
  audit:'M3 3v17h18 M7 15v-4 M12 15V6 M17 15V9',
  tube:'M8 3h8M10 3v6l-6 9q-1 3 2 3h12q3 0 2-3l-6-9V3 M7 14h10',
  split:'M5 9a3 3 0 1 0 0-6 3 3 0 1 0 0 6 M5 9v6 M5 21a3 3 0 1 0 0-6 3 3 0 1 0 0 6 M19 9a3 3 0 1 0 0-6 3 3 0 1 0 0 6 M19 9c0 8-6 3-11 8',
  bag:'M4 8h16l1 13H3z M8 10V7a4 4 0 0 1 8 0v3',
  person:'M16 8a4 4 0 1 0-8 0 4 4 0 0 0 8 0 M4 21v-2a8 5 0 0 1 16 0v2',
  expand:'M3 9V3h6m6 0h6v6m0 6v6h-6M9 21H3v-6',
  lock:'M6 10h12a2 2 0 0 1 2 2v8H4v-8a2 2 0 0 1 2-2 M8 10V7a4 4 0 0 1 8 0v3 M12 14v2',
  bars:'M4 5h15M4 12h9m-9 7h12',
  link:'M10 14l4-4 M9 7l2-2a5.5 5.5 0 1 1 8 8l-2 2M15 17l-2 2a5.5 5.5 0 1 1-8-8l2-2',
  route:'M3 5h7v6H3z M14 14h7v6h-7z M6 11v6h8 M10 8h7v6',
  offers:'M3 5a2 2 0 0 1 2-2h6l10 10-8 8L3 11z M8 8h.01 M7.25 8a.75.75 0 1 0 1.5 0 .75.75 0 1 0-1.5 0',
  grid:'M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z',
  box:'M3 7l9-5 9 5v10l-9 5-9-5z M3 7l9 5 9-5 M12 12v10 M7.5 4.5l9 5v4',
  layers:'M2 7l10-5 10 5-10 5z M2 12l10 5 10-5 M2 17l10 5 10-5',
  store:'M3 10l2-7h14l2 7a3 3 0 0 1-6 0 3 3 0 0 1-6 0 3 3 0 0 1-6 0 M5 13v8h14v-8 M10 21v-5h4v5',
  code:'M7 6l-6 6 6 6 M17 6l6 6-6 6 M14 3l-4 18',
  check:'M5 12l4.5 4.5L19 7',done:'M22 12a10 10 0 1 1-10-10 10 10 0 0 1 10 10 M7.5 12l3 3 6-6',
  shield:'M12 2l8 3v6c0 5-4 9-8 11-4-2-8-6-8-11V5z M8.5 11.5l2.5 2.5 4.5-5',
  agent:'M8 4h8l5 8-5 8H8l-5-8z M9 9l3 3-3 3 M13 15h3',
  activity:'M2 12h5l3-8 4 16 3-8h5',history:'M3 4v6h6 M3 10a9 9 0 1 1 2 8 M12 7v5l3 2',
  settings:'M3 6h5m4 0h9 M3 12h11m4 0h3 M3 18h5m4 0h9 M8 6a2 2 0 1 1 4 0 2 2 0 1 1-4 0 M14 12a2 2 0 1 1 4 0 2 2 0 1 1-4 0 M8 18a2 2 0 1 1 4 0 2 2 0 1 1-4 0',
  help:'M22 12a10 10 0 1 1-10-10 10 10 0 0 1 10 10 M9 9a3 3 0 1 1 4.6 2.5A3 3 0 0 0 12 14 M12 17h.01',
  search:'M17.5 10.5a7 7 0 1 1-14 0 7 7 0 1 1 14 0 M15.5 15.5L21 21',
  plus:'M12 5v14 M5 12h14',minus:'M5 12h14',exit:'M6 6l12 12M6 18L18 6',up:'M6 15l6-6 6 6',down:'M6 9l6 6 6-6',right:'M9 6l6 6-6 6',left:'M15 6l-6 6 6 6',
  switch:'M8 8l4-4 4 4 M8 16l4 4 4-4',arrow:'M4 12h16m-6-6 6 6-6 6',back:'M20 12H4m6-6-6 6 6 6',undo:'M9 4L3 10l6 6 M4 10h10a6 6 0 0 1 6 6v3',
  refresh:'M20 5v6h-6 M20 10A8.5 8.5 0 1 0 19 17',
  cloud:'M7 18H6a4.5 4.5 0 1 1 .7-8.95A6 6 0 0 1 18 10a4 4 0 0 1 0 8h-1 M12 21V11 M9 14l3-3 3 3',
  save:'M4 3h12l4 4v14H4z M8 3v6h8V3 M8 21v-7h8v7',
  export:'M4 15v5h16v-5 M12 3v12 M7 8l5-5 5 5',download:'M4 15v5h16v-5 M12 3v12 M7 10l5 5 5-5',
  folder:'M3 19V5a1 1 0 0 1 1-1h5l3 3h8a1 1 0 0 1 1 1v2M3 19l3-9h16l-3 9z',
  file:'M5 2h10l4 4v16H5z M14 2v5h5 M9 12h6 M9 16h6',
  copy:'M9 9h12v12H9z M5 15H3V3h12v2',trash:'M4 6h16 M9 6V3h6v3 M6 6l1 15h10l1-15 M10 10v7 M14 10v7',
  list:'M8 5h13M8 12h13M8 19h13 M3 5h.2M3 12h.2M3 19h.2',
  order:'M3 6h12M3 12h9M3 18h5M18 10v10m-3-3 3 3 3-3',
  panel:'M3 4h18v16H3z M14 4v16',keyboard:'M2 5h20v14H2z M6 9h.01 M10 9h.01 M14 9h.01 M18 9h.01 M6 12h.01 M10 12h.01 M14 12h.01 M18 12h.01 M8 15h8',
  play:'M6 3l14 9-14 9z',link:'M9 15l6-6 M10 7l3-3a5 5 0 0 1 7 7l-3 3 M14 17l-3 3a5 5 0 0 1-7-7l3-3',
  plug:'M8 3v5m8-5v5 M5 8h14v2a7 7 0 1 1-14 0z M12 17v4',bolt:'M14 2L4 14h7l-1 8L20 10h-7z',
  warning:'M11 4a1.2 1.2 0 0 1 2 0l9 16H2z M12 10v4m0 3h.01',
  info:'M22 12a10 10 0 1 1-10-10 10 10 0 0 1 10 10 M12 11v5 M12 8h.01',
  dots:'M5 12h.1 M12 12h.1 M19 12h.1',
  pen:'M4 16L16 4a3 3 0 0 1 4 4L8 20l-5 1z M14 6l4 4',
  eye:'M2 12Q12-3 22 12 12 27 2 12z M9 12a3 3 0 1 1 6 0 3 3 0 1 1-6 0',
  lock:'M5 10h14v11H5z M8 10V7a4 4 0 0 1 8 0v3 M12 14v3',
  filter:'M3 5h18l-7 8v6l-4 2v-8z',pause:'M8 5v14M16 5v14',
  trail:'M2 19L10 5l4 7 3-5 6 12z M7 11l3 2 3-2',
  image:'M3 3h18v18H3z M3 18l5-5 4 4 4-5 5 5 M7 8a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0',
  moon:'M20 15A9 9 0 0 1 9 4 9 9 0 1 0 20 15z',sun:'M7 12a5 5 0 1 1 10 0 5 5 0 1 1-10 0 M12 1v2 M12 21v2 M1 12h2 M21 12h2 M4 4l2 2 M4 20l2-2 M20 4l-2 2 M20 20l-2-2',
  screen:'M2 4h20v13H2z M12 17v4 M8 21h8',target:'M4 12a8 8 0 1 0 16 0 8 8 0 1 0-16 0 M12 1v5 M12 18v5 M1 12h5 M18 12h5 M12 12h.01',
  branch:'M6 4v7a5 5 0 0 0 5 5h9 M16 12l4 4-4 4',menu:'M3 5h18M3 12h18M3 19h18'
};
const icon=(key,size=18)=>`<svg aria-hidden="true" class="glyph" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${key==='dots'?3.5:1.75}" stroke-linecap="round" stroke-linejoin="round"><path d="${glyphs[key]||glyphs.offers}"/></svg>`;
const mark=`<img class="mark" aria-hidden="true" alt="" width="43" height="43" src="data:image/svg+xml;base64,/*UTM_MARK*/">`;
const buck=`<svg aria-hidden="true" width="17" height="17" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8.5" fill="none" stroke="currentColor" stroke-width="1.5" opacity=".84"/><path d="M5.5 6H8l2 6 2-6h2.5l-3.3 9H8.8z" fill="currentColor"/></svg>`;
let uid=0;
function panorama(){
 const i=++uid;
 const trees=(n,y,start,space,h,c)=>Array.from({length:n},(_,k)=>{
    const x=start+k*space,t=h*(.35+Math.sin(k*17+2)**2*.85);
    return `<path transform="translate(${x} ${y-Math.sin(k)*3}) scale(${t/24})" fill="${c}" d="M0-25l4 10h-2l5 9H4l5 7H-9l5-7h-3l5-9h-2z"/>`;
 }).join('');
 return `<svg class="landscape" viewBox="0 0 520 204" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
 <defs><linearGradient id="sun${i}" x2="0" y2="1"><stop stop-color="#383680"/><stop offset=".37" stop-color="#9679dc"/><stop offset=".61" stop-color="#ffbd96"/><stop offset=".8" stop-color="#d589a7"/><stop offset="1" stop-color="#4d5caa"/></linearGradient><linearGradient id="rock${i}" x2=".2" y2="1"><stop stop-color="#514499"/><stop offset="1" stop-color="#232954"/></linearGradient></defs>
 <path fill="url(#sun${i})" d="M0 0h520v204H0z"/>
 <circle cx="336" cy="87" r="34" fill="#ffdac1" opacity=".18"/><circle cx="336" cy="87" r="25" fill="#fff2cd"/>
 <path stroke="#ffd2bf" opacity=".42" d="M104 59h141 M244 67h38 M363 62h104 M378 54h27 M183 85h62 M272 113h112"/>
 <path fill="#ffdfd5" d="M161 58l64 1-17-3-12-1-4-2-11 3z M324 76h90l-15-3-25-1-6-4-4 4z" opacity=".6"/>
 <path fill="#aa74b6" d="M0 131l64-76 63 53 43-11 57-24 35 22 12-5 20 13 20-4 37 9 47-39 122 35v27z"/>
 <path fill="#785daf" d="M0 129l134-47 90 37 49-10 32 8 39-5 53-26 13 3 60-55 50 46v51z"/>
 <path fill="#564796" d="M520 130H354l95-51 23-41 17 12z"/>
 <path fill="url(#rock${i})" d="M0 135V70l35 13 59-32 17 3 32-35 40 40 21 6 46 43 57 24z"/>
 <path fill="#8e7dd1" d="M143 19l-8 38 10 12-27 21-39-8-28 6 43-37 17 3z"/>
 <path fill="#ffe7dc" d="M73 68l21-17 17 3 32-35 40 40-22-9-4 9-14-23-9 13-22 13-11-3-28 9z"/>
 <path fill="#e1b9f0" d="M143 19l6 25 8 15-14-23-9 13-22 13 10-18z"/>
 <path fill="#484486" d="M0 93l33-40 42 45 46 17 58 23H0z M284 134l76-11 70-34 43-6 47-34v88z"/>
 <path fill="#ec9ca8" d="M168 136l161-2 58 4-73 3-196 2z"/>
 <path fill="#ffd4a2" d="M291 136l87 1-54 2 27 3-38 1 29 2-18 2 14 3-7 3-12-1 5-3-23-3 11-2-16-3 24-2z"/>
 <path fill="#ffc9c3" opacity=".6" d="M253 153h49l-19 2z M277 163h85l-21 2z M201 147h54l-41 2z M315 175h22l-31 3z"/>
 <path fill="#282a61" d="M0 96l64 3 52 22 20-1 65 17 37 11-122 4L0 138z M366 144l42-24 48-9 64-38v78z"/>
 ${trees(16,136,0,10,34,'#282a61')}${trees(12,135,415,10,36,'#282a61')}
 <path fill="#171c43" d="M0 111l127 41 36 15 86 12 40 25H0z M520 133l-130 35-57 36h187z"/>
 ${trees(13,169,-5,12,55,'#171c43')}${trees(8,174,425,14,60,'#171c43')}
 <path fill="#0e1537" d="M0 167l79 1 84 36H0z M520 147l-63 23-38 34h101z"/>
 ${trees(6,197,12,17,100,'#0e1537')}${trees(5,198,460,16,90,'#0e1537')}
 <path stroke="#211e51" stroke-width="2" fill="none" stroke-linecap="round" d="M252 55l7 3 7-5 M227 47l4 2 4-3 M272 42l5 3 6-4"/>
 </svg>`;
}
const illustrations={
 pass:['#8759e5','#352983',`<g transform="rotate(-21 32 32)"><path fill="#43268d" d="M11 18h42v10q-10 6 0 12v10H11V40q10-6 0-12z"/><path fill="#ffdf91" d="M11 15h42v10q-10 6 0 12v10H11V37q10-6 0-12z"/><path fill="#f99e49" d="M15 18h34v5q-10 8 0 16v5H15v-5q10-8 0-16z"/><path fill="#ce542e" d="M17 20h30v2q-11 9 0 18v2H17v-2q11-9 0-18z"/><path fill="#ffb958" d="M32 20l3 7 8 1-6 6 1 8-6-4-6 4 1-8-6-6 8-1z"/><path fill="#fff0be" d="M32 20l3 7 8 1-11 3-11-3 8-1z"/><path fill="#fff4c7" d="M11 15h42v2H11z"/></g>`],
 crystal:['#217c9f','#123965',`<path fill="#118eb2" d="M32 56L17 36l7-20 13-9 10 17-8 23z"/><path fill="#55f2ff" d="M32 55L26 31l6-15 6-8 1 19z"/><path fill="#d8fffb" d="M17 36l7-20 14-8-8 22z"/><path fill="#68c2ff" d="M38 8l9 16-8 3z"/><path fill="#2d97de" d="M17 36l13-6 2 25z M39 27l8-3-15 31z"/><path fill="#7cf4ef" d="M32 55l10-19 15-5-4 15z"/><path fill="#d6fffe" d="M42 36l15-5-11 11z"/><path fill="#558ceb" d="M46 42l11-11-4 15-21 9z"/><path fill="#82f1ff" d="M10 24l13 12 5 19L9 40z"/><path fill="#b1ffff" d="M10 24l6 15 12 16-5-19z"/><path fill="#2384d0" d="M10 24l6 15-7 1z"/>`],
 crate:['#df8451','#763733',`<path fill="#6f3221" d="M10 20l24-9 21 10v25l-25 9-20-10z"/><path fill="#ffcb6e" d="M10 20l24-9 21 10-25 10z"/><path fill="#bf592d" d="M30 31l25-10v22l-25 9z"/><path fill="#e98838" d="M30 31L10 20v22l20 10z"/><path fill="#8d4229" d="M30 38l25-10v3l-25 10-20-10v-3z"/><path fill="#fff1af" d="M16 18l6-2 21 10-6 2z M43 15l5 2-25 10-5-3z"/><path fill="#ffc84c" d="M37 28l6-2v21l-6 3z"/><path fill="#fff4a2" d="M18 24l5 3v22l-5-3z"/><path fill="#593024" d="M44 29l6-2v8l-6 2z"/><path fill="#ffe18b" d="M45 30l4-2v5l-4 2z"/>`],
 badge:['#b76cbd','#5b2f76',`<path fill="#7145dd" d="M20 30l-6 26 11-6 6 7 3-19 6 19 4-8 10 3-10-26z"/><path fill="#ffad4c" d="M32 7l18 10v20L32 48 14 37V17z"/><path fill="#ffe594" d="M32 7l18 10-18 11-18-11z"/><path fill="#ffca5d" d="M32 28l18-11v20L32 48z"/><path fill="#a64853" d="M32 13l13 7v14l-13 8-13-8V20z"/><path fill="#fff0a3" d="M32 16l3 8 8 1-6 5 2 8-7-4-7 4 2-8-6-5 8-1z"/>`],
 compass:['#3c9883','#174751',`<circle cx="32" cy="12" r="5" stroke="#f3d383" stroke-width="3" fill="none"/><circle cx="32" cy="35" r="20" fill="#a96838"/><circle cx="32" cy="33" r="20" fill="#ffde88"/><circle cx="32" cy="33" r="16" fill="#194761"/><circle cx="32" cy="33" r="13" stroke="#71bdbe" stroke-dasharray="1 4" fill="none"/><path fill="#e5faf1" d="M20 45l6-16 18-10-7 17z"/><path fill="#ff805b" d="M26 29l18-10-7 17z"/><path fill="#e44f42" d="M31 33l13-14-7 17z"/><circle cx="32" cy="32" r="3" fill="#fad891"/>`],
 lantern:['#536bc0','#30355f',`<path d="M25 18V9q7-5 14 0v9" fill="none" stroke="#a8c8f6" stroke-width="3"/><path fill="#e2a84d" d="M18 23h28l-3 26H21z"/><path fill="#fff3b7" d="M22 23h20l-3 26H25z"/><path fill="#fb9c4d" d="M32 27q-3 8-7 12c-2 13 17 13 14 0z"/><path fill="#fff6c7" d="M32 35q-1 4-3 6c-2 5 8 6 6 0z"/><path fill="#2b214c" d="M15 22l10-10h14l10 10v4H15z M17 48h30l2 6H15z"/><path fill="#81a3d8" d="M15 22l10-10h6l-6 10z M17 48h30v2H17z"/>`],
 bundle:['#7865dd','#2f285f',`<path fill="#c1b2ff" d="M9 22l23-12 23 12-23 12z"/><path fill="#8571ed" d="M9 22l23 12v22L9 44z"/><path fill="#674fbc" d="M55 22L32 34v22l23-12z"/><path fill="#ffde80" d="M17 18l6-3 24 12-6 3z M41 15l6 3-24 12-6-3z"/><path fill="#ffb455" d="M41 30l6-3v21l-6 4z"/><path fill="#ffeaa2" d="M17 27l6 3v22l-6-4z"/><path fill="#d87f37" d="M32 20C17 21 16 7 23 7q5-1 9 9 4-10 9-9c7 0 6 14-9 13z"/><path fill="none" stroke="#ffe399" stroke-width="3" d="M32 20C17 21 16 7 23 7q5-1 9 9 4-10 9-9c7 0 6 14-9 13z"/>`]
};
function art(row,large=false){
 const t=thumbnail(row);
 if(t)return `<span aria-hidden="true" class="art realArt${large?' big':''}" title="${personalThumbnail(row)?'Local artwork preview':'4.x project PNG · display only'}"><img src="${esc(t)}" alt=""></span>`;
 const key=String([row.verseKey,row.iconTexture,row.name].join(' ')).toLowerCase();
 let type=row.items?'bundle':/shard|prism|gem|crystal/.test(key)?'crystal':/crate|box|supply/.test(key)?'crate':/compass/.test(key)?'compass':/star|badge/.test(key)?'badge':/light|lantern/.test(key)?'lantern':/pass|ticket/.test(key)?'pass':row.itemType==='consumable'?'crystal':'badge';
 let [a,b,shape]=illustrations[type];
 if(row.parent){a='#b9476e';b='#6b254b';}
 else if(row.kind==='Durable'&&type==='pass'){a='#277ead';b='#1d446d';}
 return `<span aria-hidden="true" class="art${large?' big':''}" title="Local category illustration" style="--a:${a};--b:${b}"><svg viewBox="0 0 64 64"><path opacity=".12" d="M-4 42L35 0H52L-4 59z M19 64l46-44v38z" fill="#fff"/><path fill="#fff" opacity=".78" d="M12 10l1 4 4 1-4 1-1 4-1-4-4-1 4-1z M51 8v4l3 1-3 1-1 3-1-3-3-1 3-1z M9 43l1 3 2 1-2 1-1 3-1-3-3-1 3-1z"/><g class="piece">${shape}</g></svg></span>`;
}
