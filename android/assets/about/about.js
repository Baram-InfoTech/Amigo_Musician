'use strict';
const tr = window.amigoText;
const byId = id => document.getElementById(id);
const params = new URLSearchParams(location.search);
document.documentElement.dataset.tone = params.get('tone') || 'system';
let notices, selection = 0;
async function read(path, json = false) {
    const res = await fetch(path);
    if (!res.ok) throw Error('앱 정보 자료를 열 수 없습니다.');
    return json ? res.json() : res.text();
}
function link(element, url) {
    element.href = url;
    // Android는 WebView가 외부 앱으로 넘기기 직전에 직접 복사한다.
    if (params.has('native')) return;
    if (!url.startsWith('mailto:')) {
        element.target = '_blank';
        element.rel = 'noopener noreferrer';
    }
    // 라이선스 항목을 바꿔도 현재 주소만 한 번 복사한다. 링크 이동은 브라우저에 맡긴다.
    element.onclick = async () => {
        const address = url.replace(/^mailto:/, '');
        byId('error').textContent = '';
        try {
            await navigator.clipboard.writeText(address);
        } catch {
            failed(new Error('클립보드에 복사하지 못했습니다. ' + address));
        }
    };
}
async function showProduct() {
    const catalog = await read('catalog.json', true);
    const app = params.get('app') === 'player' ? 'player' : 'instrument';
    const product = catalog.apps[app];
    if (params.has('native')) {
        const privacy = byId('privacy');
        const frame = privacy.querySelector('iframe');
        privacy.hidden = false;
        frame.src = frame.dataset.src;
    }
    byId('icon').src = '/amigo-' + app + '.svg';
    byId('name').textContent = tr(product.name);
    const version = params.get('version') || (await read('version')).trim();
    byId('version').textContent = tr('버전') + ' ' + version + '  ·  MIT';
    byId('description').textContent = tr(product.description);
    byId('developer').textContent = catalog.developer.ko + ' / ' + catalog.developer.en;
    const contact = byId('contact');
    if (catalog.developer.contact_email) {
        contact.textContent = catalog.developer.contact_email;
        link(contact, 'mailto:' + catalog.developer.contact_email);
        contact.parentElement.hidden = false;
    }
    const links = byId('links');
    for (const item of catalog.links) {
        const url = item.url?.trim();
        if (!url) continue;
        const el = document.createElement('a');
        el.textContent = tr(item.label);
        link(el, url);
        links.append(el);
        links.hidden = false;
    }
}
async function detail() {
    const token = ++selection, item = notices[Number(byId('components').value)];
    byId('component').textContent = item?.name || '';
    byId('source').hidden = !item?.url;
    byId('text').textContent = '';
    if (!item) return;
    if (item.url) link(byId('source'), item.url);
    const texts = await Promise.all(item.texts.map(name => read('notices/' + name)));
    if (token === selection) byId('text').textContent = texts.join('\n\n');
}
function filter() {
    const needle = byId('search').value.toLowerCase().trim();
    const select = byId('components');
    select.replaceChildren();
    notices.forEach((item, i) => {
        const label = item.name + ' · ' + item.license;
        if (label.toLowerCase().includes(needle)) select.add(new Option(label, i));
    });
    if (select.options.length) select.selectedIndex = 0;
    if (select.options.length) {
        detail().catch(failed);
    } else {
        selection++;
        byId('component').textContent = '검색 결과 없음';
        byId('source').hidden = true;
        byId('text').textContent = '';
    }
}
function failed(error) { byId('error').textContent = error.message; }
byId('credits').onclick = async () => {
    try {
        notices ??= await read('notices/index.json', true);
        byId('product').hidden = true; byId('licenses').hidden = false;
        filter(); byId('search').focus();
    } catch (e) { failed(e); }
};
byId('back').onclick = () => { byId('licenses').hidden = true; byId('product').hidden = false; byId('credits').focus(); };
byId('search').oninput = filter;
byId('components').onchange = () => detail().catch(failed);
showProduct().catch(failed);
