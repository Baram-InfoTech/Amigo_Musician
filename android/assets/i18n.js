// 패키지에 내장한 문구만 사용한다. 사용자 악기 이름과 파일명, 가사, 입력값은 번역하지 않는다.
(() => {
    const { languages, rtl, strings } = window.AmigoPacks;
    const selector = document.getElementById('language');
    const storageKey = 'amigo.instrument.language';
    const query = new URLSearchParams(location.search).get('lang');
    function resolve(tag) {
        const s = tag.toLowerCase().replace(/_/g, '-').split(/[.@]/)[0];
        let [base, ...region] = s.split('-');
        if (base === 'zh') {
            if (region[0] === 'yue') base = 'yue';
            else if (s.startsWith('zh-min-nan') || region[0] === 'nan') base = 'nan';
            else base = !region.includes('hans') && region.some(r => ['tw','hk','hant','mo'].includes(r))
                ? 'zh-Hant' : 'zh-Hans';
        }
        if (base === 'iw') base = 'he';
        if (base === 'in') base = 'id';
        return languages.findIndex(([code]) => code === base);
    }
    let selected = -1;
    function tr(key) {
        const row = Object.prototype.hasOwnProperty.call(strings, key) && strings[key];
        return selected > 0 && row ? row[selected - 1] ?? row[0] : key;
    }
    // 초기 HTML의 고정 텍스트 노드만 기억한다. 스크립트가 나중에 만든 목록은 직접 갱신한다.
    const update = [];
    const walker = document.createTreeWalker(document, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        const text = n.data, key = text.trim();
        if (Object.prototype.hasOwnProperty.call(strings, key)) update.push(() => { n.data = text.replace(key, () => tr(key)); });
    }
    for (const attr of ['title','placeholder','aria-label']) {
        for (const el of document.querySelectorAll('[' + attr + ']')) {
            const key = el.getAttribute(attr);
            update.push(() => el.setAttribute(attr, tr(key)));
        }
    }
    function apply(pref) {
        const system = navigator.languages.map(resolve).find(i => i >= 0) ?? 1;
        const manual = resolve(pref);
        selected = manual < 0 ? system : manual;
        const code = languages[selected][0];
        document.documentElement.lang = code;
        document.documentElement.dir = rtl.includes(code) ? 'rtl' : 'ltr';
        for (const fn of update) fn();
        if (selector) {
            selector.options[0].text = tr('시스템 설정') + ' · ' + languages[system][1];
            selector.value = manual < 0 ? 'auto' : code;
            selector.title = tr('언어') + ' / Language · ' + selector.selectedOptions[0].text;
        }
        window.dispatchEvent(new Event('amigo-language'));
    }
    window.amigoText = tr;
    if (selector) {
        selector.add(new Option('', 'auto'));
        for (const [code, name] of languages) selector.add(new Option(name, code));
        selector.onchange = () => {
            apply(selector.value);
            localStorage.setItem(storageKey, selector.value);
        };
        window.addEventListener('languagechange', () => apply(selector.value));
    }
    apply(selector ? localStorage.getItem(storageKey) ?? 'auto' : query || 'auto');
})();
