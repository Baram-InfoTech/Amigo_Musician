// 실제 연주면 HTML을 사용한다. 네트워크와 오디오 장치 없이 언어 변경과 줄바꿈을 검사한다.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');
const pageUrl = pathToFileURL('android/assets/index.html').href;

(async () => {
    const browser = await chromium.launch({executablePath:process.argv[2]});
    try {
        const page = await browser.newPage({locale:'zh-TW'});
        const errors = [];
        page.on('pageerror', e => errors.push(e.message));
        await page.addInitScript(() => {
            window.Amigo = {setPlaying() {}, send() {}, discover() {}};
        });
        await page.goto(pageUrl);
        await page.evaluate(() => linkState(true, '+surface Phone 1'));
        const current = () => page.getAttribute('html','lang');
        assert.equal(await current(), 'zh-Hant');
        const codes = await page.evaluate(() => AmigoPacks.languages.map(([code]) => code));
        assert.equal(new Set(codes).size, 26);
        await page.evaluate(() => document.getElementById('newname').value = '음량');
        for (const width of [320, 360, 640, 1280]) {
            await page.setViewportSize({width,height:width === 640 ? 360 : 740});
            for (const code of codes) {
                await page.selectOption('#language', code);
                assert.equal(await current(),code);
                const problems = await page.evaluate(async () => {
                    await document.fonts.ready;
                    const bad = [];
                    const column = AmigoPacks.languages.findIndex(([c]) => c === document.documentElement.lang);
                    for (const [key, row] of Object.entries(AmigoPacks.strings)) {
                        if (column && !row[column - 1] && amigoText(key) !== row[0]) bad.push(key);
                    }
                    // 네이티브 select는 글자가 잘려도 scrollWidth가 그대로라서 직접 잰다.
                    const pad = stock('keypad').zones[0];
                    if (padCaption(pad) !== amigoText('재생') || padCaption({ label: '재생' }) !== '재생')
                        bad.push('keypad label');
                    if (issueText('PC 접속 · 응답 시간 초과') !== amigoText('PC 접속') + ' · ' + amigoText('응답 시간 초과'))
                        bad.push('connection error');
                    const locale = document.querySelector('#language');
                    if (!locale.title.includes(locale.selectedOptions[0].text) ||
                        !locale.getAttribute('aria-label') || locale.offsetWidth < 40) bad.push('locale control');
                    for (const [mode,key] of [['system','시스템'],['light','라이트 테마'],['dark','다크 테마']]) {
                        if (document.querySelector('button[data-theme="'+mode+'"]').textContent.trim() !== amigoText(key))
                            bad.push('theme ' + mode);
                    }
                    const metrics = document.createElement('canvas').getContext('2d');
                    const check = root => {
                        if (root.scrollWidth > root.clientWidth + 1) bad.push(root.id || 'document');
                        for (const el of root.querySelectorAll('button,select,input,h1,h2,strong')) {
                            const rect = el.getBoundingClientRect();
                            if (rect.width && el.matches('select') && el.id !== 'language') {
                                const css = getComputedStyle(el);
                                metrics.font = css.font;
                                const room = el.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight) - 16;
                                // 지구본은 시스템의 선택 메뉴를 열고, 나머지는 선택 칸 안에 직접 표시한다.
                                for (const option of el.options) {
                                    if (metrics.measureText(option.text).width > room + 2)
                                        bad.push(el.id + ' → ' + option.text);
                                }
                            }
                            if (rect.width && (rect.left < -1 || rect.right > innerWidth + 1 ||
                                (el.matches('button,strong,h1,h2') && el.scrollWidth > el.clientWidth + 1)))
                                bad.push(el.id || el.textContent);
                        }
                    };
                    check(document.documentElement);
                    for (const id of ['create','pair','grid','bankDialog']) {
                        const dialog = document.getElementById(id);
                        dialog.showModal();
                        if (id === 'pair') document.getElementById('manual').open = true;
                        check(dialog);
                        dialog.close();
                    }
                    if (document.querySelector('#gallery h1').textContent !== amigoText('악기 보관함') ||
                        document.querySelector('#cards strong').textContent !== amigoText('피아노') ||
                        document.getElementById('newname').value !== '음량' ||
                        document.documentElement.dir !== (AmigoPacks.rtl.includes(document.documentElement.lang) ? 'rtl' : 'ltr'))
                        bad.push('translation');
                    for (const kind of ['keys','keypad']) {
                        open(stock(kind), true);
                        await img.decode();
                        resize();
                        check(document.documentElement);
                        dirty = false;
                        goBack();
                    }
                    return bad;
                });
                if (problems.length) errors.push({width,code,problems});
            }
        }
        await page.reload();
        assert.equal(await current(),'qya');
        await page.emulateMedia({colorScheme:'light'});
        await page.click('[data-theme=dark]');
        await page.reload();
        const tone = () => page.getAttribute('html','data-tone');
        assert.equal(await tone(),'dark');
        await page.click('[data-theme=light]');
        await page.emulateMedia({colorScheme:'dark'});
        assert.equal(await tone(),'light');
        await page.click('[data-theme=system]');
        assert.equal(await tone(),'dark');
        await page.emulateMedia({colorScheme:'light'});
        await page.waitForSelector('html[data-tone=light]');
        await page.selectOption('#language','auto');
        await page.reload();
        assert.equal(await current(),'zh-Hant');
        assert.deepEqual(errors,[]);
        console.log('26 languages × 4 sizes, gallery, dialogs and editors, system locale and persistence OK');
    } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
