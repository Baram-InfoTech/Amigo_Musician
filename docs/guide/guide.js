// 두 페이지가 URL, 저장한 선택, 브라우저 언어 순으로 같은 설정을 사용한다.
const Guide = (() => {
    const langKey = 'amigo-handbook-language';
    const logo = document.querySelector('#mast svg');
    const url = new URL(location.href);
    const choices = ['auto', 'ko', 'en'];
    let stored;
    try {
        stored = localStorage.getItem(langKey);
    } catch {
        /* 저장소 없는 오프라인 뷰어 */
    }
    const requested = url.searchParams.get('lang');
    let preference = choices.includes(requested) ? requested : choices.includes(stored) ? stored : 'auto';
    function language() {
        if (preference !== 'auto') return preference;
        const languages = navigator.languages?.length ? navigator.languages : [navigator.language];
        return (
            languages
                .map((tag) => tag.toLowerCase().split('-')[0])
                .find((tag) => tag === 'ko' || tag === 'en') || 'ko'
        );
    }
    // 애니메이션의 매 프레임마다 브라우저 언어 목록을 다시 해석하지 않는다.
    let activeLanguage = language();
    const tr = (ko, en) => (activeLanguage === 'en' ? en : ko);
    function link(file, fragment = '') {
        return file + (preference === 'auto' ? '' : '?lang=' + preference) + fragment;
    }
    const paths = {
        wave: 'M2 13h3l2-7 3 14 3-18 3 16 2-8 2 3h2',
        book: 'M3 4h6q3 0 3 3 0-3 3-3h6v14h-6q-3 0-3 3 0-3-3-3H3z M12 7v14',
        play: 'm7 4 13 8-13 8z',
        pause: 'M8 5v14m8-14v14',
        keys: 'M3 5h18v14H3z M9 5v14m6-14v14m-8-14v7m6-7v7m6-7v7',
        tracks: 'M2 6h20M2 12h20M2 18h20 M4 5h6v2H4z M13 11h6v2h-6z M8 17h4v2H8z',
        edit: 'm4 16 11-11 4 4L8 20l-5 1z M13 7l4 4',
        info: 'M4 5h16v14H4z M7 9h10m-10 4h7',
        score: 'M6 18V6l12-3v12M6 16c-5-1-6 5-2 5 2 0 2-2 2-3m12-5c-5-1-6 5-2 5 2 0 2-2 2-3',
        space: 'm12 2 9 5v10l-9 5-9-5V7z M3 7l9 5 9-5m-9 5v10',
        arrow: 'M4 12h15m-6-6 6 6-6 6',
        download: 'M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5',
        repeat: 'M5 8a8 8 0 1 1-1 7M5 3v5h5',
        back: 'm15 5-7 7 7 7',
        next: 'm9 5 7 7-7 7',
        volume: 'm3 9 5 0 5-4v14l-5-4H3z M17 8q4 4 0 8',
        globe: 'M2 12a10 10 0 1 0 20 0 10 10 0 0 0-20 0m0 0h20M12 2q-9 10 0 20 9-10 0-20',
        folder: 'M2 6h8l2 3h10l-2 11H2z',
        history: 'M5 5v14m0-11q0 4 8 4t6 7 M3 5a2 2 0 1 0 4 0 2 2 0 0 0-4 0',
    };
    function icon(name) {
        return (
            '<svg class="icon" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="' +
            paths[name] +
            '"/></svg>'
        );
    }
    function contactControl() {
        const contact = document.querySelector('#contact');
        const encoded = contact.dataset.contact;
        if (!encoded) {
            const project = document.createElement('a');
            project.href = 'https://github.com/Baram-InfoTech/Amigo_Musician';
            project.textContent = 'GitHub';
            contact.replaceChildren(project);
            return;
        }
        const existing = contact.querySelector('a[href^="mailto:"]');
        if (existing) return;
        const button = document.createElement('button');
        button.type = 'button';
        button.textContent = tr('문의 이메일 보기', 'Show contact email');
        button.onclick = () => {
            // 정적 페이지와 초기 DOM에는 주소를 넣지 않고, 요청할 때 링크를 만든다.
            const address = atob(encoded);
            const email = document.createElement('a');
            email.href = 'mailto:' + address;
            email.textContent = address;
            contact.replaceChildren(email);
            email.focus();
        };
        contact.replaceChildren(button);
    }
    function header() {
        const page = document.body.dataset.page;
        document.documentElement.lang = activeLanguage;
        contactControl();
        // 하단의 공통 이동 링크도 현재 언어와 오프라인 상대 경로를 유지한다.
        document.querySelector('#guide-links').innerHTML =
            `<a href="${link('instruments.html')}">${tr('악기 검색', 'Instrument search')}</a> ·
             <a href="${link('privacy.html', tr('#ko', '#en'))}">${tr('개인정보 처리방침', 'Privacy policy')}</a>`;
        document.querySelector('#company').textContent = tr(
            '개발·관리 · 바람정보기술 유한책임회사',
            'Developed and maintained by Baram InfoTech LLC.',
        );
        const manual = tr('사용 설명서', 'Handbook'),
            tutorial = tr('튜토리얼', 'Tutorial');
        document.title = (page === 'manual' ? manual : tutorial) + ' · Amigo Musician';
        document.querySelector('#mast').innerHTML =
            `<a class="skip" href="#main">${tr('본문으로', 'Skip to content')}</a><div class="bar">
            <a class="brand" href="${link('index.html')}">Amigo Musician</a>
            <nav aria-label="${tr('문서', 'Documentation')}"><a href="${link('index.html')}" ${page === 'manual' ? 'aria-current="page"' : ''}>${manual}</a>
            <a href="${link('tutorial.html')}" ${page === 'tutorial' ? 'aria-current="page"' : ''}>${tutorial}</a></nav>
            <label class="language">${icon('globe')}<select aria-label="${tr('문서 언어', 'Documentation language')}">
            <option value="auto">${tr('자동 · 한국어', 'Auto · English')}</option><option value="ko">한국어</option><option value="en">English</option></select></label></div>`;
        document.querySelector('#mast .brand').prepend(logo);
        const select = document.querySelector('.language select');
        select.value = preference;
        select.onchange = () => {
            preference = select.value;
            try {
                localStorage.setItem(langKey, preference);
            } catch {}
            const here = new URL(location.href);
            here.searchParams.set('lang', preference);
            try {
                history.replaceState(null, '', here);
            } catch {}
            document.dispatchEvent(new Event('guide-language'));
            document.querySelector('.language select').focus();
        };
    }
    function start(draw) {
        const render = () => {
            activeLanguage = language();
            header();
            draw();
        };
        document.addEventListener('guide-language', render);
        window.addEventListener('languagechange', () => {
            if (preference === 'auto') render();
        });
        render();
        if (location.hash) document.getElementById(location.hash.slice(1))?.scrollIntoView();
    }
    const sample = (name) => document.body.dataset.examples + name;
    return { tr, link, icon, start, sample };
})();
