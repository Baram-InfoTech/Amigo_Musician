// Playwright와 Chromium이 준비된 환경에서 빌드한 사이트 또는 체크아웃을 직접 연다.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const { resolve } = require('node:path');
const { pathToFileURL, fileURLToPath } = require('node:url');
const { existsSync, readFileSync } = require('node:fs');
const root = process.argv[2] || 'docs/guide';
const url = (name) => pathToFileURL(resolve(root, name + '.html')).href;
async function checkImages(page, count) {
    const images = page.locator('svg[data-screen]');
    assert.equal(await images.count(), count);
    const fonts = await page.evaluate(async () => {
        await document.fonts.ready;
        return [...document.fonts].filter(font => font.status === 'loaded').map(font => font.family).sort();
    });
    assert.deepEqual(fonts, ['KeyKR', 'KeyMono', 'KeyUI']);
    await images.evaluateAll(screens => {
        for (const svg of screens) {
            const { width, height } = svg.viewBox.baseVal;
            if (width !== 1230 || height !== 800 || !svg.getBoundingClientRect().height ||
                !svg.querySelector('title') || !svg.querySelector('path') ||
                !svg.querySelector('text') || [...svg.querySelectorAll('text')].some(t => !t.getBBox().width))
                throw Error('잘못된 SVG 화면: ' + svg.dataset.screen);
        }
    });
}

// 원본 SVG 좌표로 비교해 화면 크기, 확대 배율, RTL 페이지의 영향을 분리한다.
function checkScreenGeometry(time) {
    if (time !== undefined) {
        const seek = document.querySelector('#seek');
        seek.value = time;
        seek.dispatchEvent(new Event('input'));
    }
    const lang = document.documentElement.lang;
    const images = document.querySelectorAll('svg[data-screen]');
    if (images.length !== (time === undefined ? 11 : 1)) throw Error('missing screens');
    for (const image of images) {
        const trigger = image.closest('button');
        const name = lang + ' / ' + image.dataset.screen;
        if (image.getAttribute('lang') !== lang) throw Error('language ' + name);
        const labels = [...image.querySelectorAll('text')];
        const boxes = labels.map(t => t.getBBox());
        for (const [i, box] of boxes.entries()) {
            const node = labels[i];
            if (box.x < -.1 || box.x + box.width > 1230.1 || !box.width)
                throw Error('bounds ' + name + ' ' + node.textContent);
            for (let j = 0; j < i; j++) {
                if (Math.abs(node.y.baseVal[0].value - labels[j].y.baseVal[0].value) > 7) continue;
                const other = boxes[j];
                if (Math.min(box.x + box.width, other.x + other.width) - Math.max(box.x, other.x) > 1)
                    throw Error('overlap ' + name + ' ' + node.textContent + ' / ' + labels[j].textContent);
            }
        }
        trigger.click();
        const modal = document.querySelector('dialog.shot-zoom[open]');
        const copy = modal.querySelector('.shot-image');
        const markers = button => [...button.querySelectorAll('span')].map(pin => pin.style.cssText).join('|');
        if (!markers(trigger) || markers(trigger) !== markers(copy)) throw Error('markers ' + name);
        copy.click();
        const enlarged = copy.querySelectorAll('text');
        if (labels.length !== enlarged.length) throw Error('label count ' + name);
        for (const [i, label] of enlarged.entries()) {
            const box = label.getBBox();
            if (label.textContent !== labels[i].textContent ||
                ['x','y','width','height'].some(k => Math.abs(box[k] - boxes[i][k]) > .05))
                throw Error('zoom ' + name + ' ' + label.textContent);
        }
        modal.close();
        modal.remove();
    }
}

async function checkZoom(page, trigger) {
    const modal = page.locator('dialog.shot-zoom');
    await page.locator(trigger).first().click();
    const image = modal.locator('svg');
    const initial = await image.boundingBox();
    assert.ok(initial && initial.width > 0);
    await image.click();
    assert.ok((await image.boundingBox()).width > initial.width);
    assert.equal(await image.locator('[id]').count(), 0);
    const pins = modal.locator('button[aria-pressed]').first();
    await pins.click();
    assert.equal(await modal.locator('.shot-image span:visible').count(), 0);
    await pins.click();
    assert.equal(await modal.locator('.shot-image span:visible').count(), 3);
    await page.keyboard.press('Escape');
    await modal.waitFor({ state: 'detached' });
}

// HTML 한 장만 전달되는 미리보기를 재현한다. 스크립트가 꺼져도 모든 장면을 읽을 수 있어야 한다.
async function verifyPreview(browser) {
    for (const javaScriptEnabled of [true, false]) {
        const page = await browser.newPage({ javaScriptEnabled });
        try {
            const requests = [];
            await page.route('**/*', route => {
                requests.push(route.request().url());
                return route.abort();
            });
            for (const [name, count] of [['index', 11], ['tutorial', 8]]) {
                await page.goto('about:blank');
                await page.setContent(readFileSync(resolve(root, name + '.html'), 'utf8'));
                assert.equal(await page.locator('img, image, script[src], link[rel=stylesheet]').count(), 0);
                if (javaScriptEnabled) {
                    await page.selectOption('.language select', 'en');
                    if (name === 'tutorial') await scrub(page, '#seek', 56);
                    await checkImages(page, name === 'index' ? count : 1);
                    await checkZoom(page, '.shot-image');
                } else {
                    await checkImages(page, count);
                }
            }
            assert.deepEqual(requests, []);
        } finally {
            await page.close();
        }
    }
}
async function checkLayout(page) {
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), 0);
    for (const href of await page
        .locator('a[download]')
        .evaluateAll((links) => links.map((a) => a.href))) {
        if (href.startsWith('file:')) assert.ok(existsSync(fileURLToPath(href)), href);
    }
}

async function verifyVideos(browser) {
    const page = await browser.newPage({ viewport: { width: 390, height: 820 }, locale: 'ko' });
    page.setDefaultTimeout(8000);
    const requests = [];
    page.on('request', request => {
        if (request.url().endsWith('.mp4')) requests.push(request.url());
    });
    await page.goto(url('index') + '?lang=en#demo-player');
    await page.evaluate(() => document.fonts.ready);
    await page.locator('#demo-player h3').waitFor();
    assert.equal(await page.locator('#demos video').count(), 2);
    assert.match(await page.locator('#demo-player h3').textContent(), /Amigo Player/);
    // 모바일 직접 링크는 고정 목차 바로 아래에서 시작해야 영상 제목이 가려지지 않는다.
    const toc = await page.locator('.contents').boundingBox();
    const gap = (await page.locator('#demo-player').boundingBox()).y - (toc.y + toc.height);
    assert.ok(gap >= 0 && gap < 32, 'Video heading offset from navigation: ' + gap);
    assert.deepEqual(requests, []);
    const playable = await page.evaluate(() =>
        !!document.createElement('video').canPlayType('video/mp4; codecs="avc1.640032, mp4a.40.2"'));
    for (const [app, file, length] of [['Musician', 'Timeline', 63], ['Player', 'Player', 219]]) {
        const article = page.locator('#demo-' + app.toLowerCase());
        const video = article.locator('video');
        const src = 'videos/Amigo' + file + '.mp4';
        assert.ok((await article.locator('h3').textContent()).includes('Amigo ' + app));
        assert.equal(await video.getAttribute('data-duration'), Math.floor(length / 60) + ':' + String(length % 60).padStart(2, '0'));
        assert.equal(await video.getAttribute('src'), src);
        const link = article.locator('.film-info a');
        assert.equal(await link.getAttribute('href'), src);
        if (page.url().startsWith('file:')) {
            assert.equal(await link.getAttribute('target'), '_blank');
        } else {
            assert.ok(await link.evaluate(a => a.hasAttribute('download')));
        }
        assert.equal(await video.getAttribute('preload'), 'none');
        assert.match(await video.getAttribute('poster'), /^data:image\/webp;base64,/);
        if (app === 'Musician') {
            const track = video.locator('track[srclang="ko"]');
            await track.evaluate(el => { el.track.mode = 'hidden'; });
            await page.waitForFunction(() => document.querySelector('#demo-musician track').readyState === 2);
            assert.equal(await track.evaluate(el => el.track.cues.length), 15);
        }
        if (!playable) continue;
        await video.evaluate(v => { v.muted = true; });
        await article.locator('button').click();
        await page.waitForFunction(name => {
            const v = document.querySelector('video[data-app="' + name + '"]');
            if (v.error) throw Error(v.error.message);
            return v.currentTime > 0 && v.videoWidth > 0;
        }, app, {timeout: 20000});
        assert.equal(await page.locator('#demos video').evaluateAll(vs => vs.filter(v => !v.paused).length), 1);
        assert.ok(await video.evaluate((v, seconds) => Math.abs(v.duration - seconds) < .1, length));
        await video.evaluate(v => { v.currentTime = v.duration - 10; });
        await page.waitForFunction(name => {
            const v = document.querySelector('video[data-app="' + name + '"]');
            if (v.error) throw Error(v.error.message);
            return !v.seeking && v.currentTime > v.duration - 11;
        }, app, {timeout: 20000});
    }
    console.log('Video links and posters OK. H.264 playback and seeking:', playable ? 'OK' : 'skipped (codec unavailable)');
    await page.close();
}
async function scrub(page, id, value) {
    await page.locator(id).evaluate((el, n) => {
        el.value = n;
        el.dispatchEvent(new Event('input'));
    }, value);
}
async function capture(page, selector, name) {
    if (process.argv[3])
        await page.locator(selector).screenshot({ path: resolve(process.argv[3], name + '.png') });
}
async function verify(browser, lang, width) {
    const page = await browser.newPage({
        viewport: { width, height: 950 },
        locale: lang,
        reducedMotion: 'reduce',
    });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (msg) => {
        if (msg.type() === 'error') errors.push(msg.text());
    });
    await page.goto(url('index'));
    await checkImages(page, 11);
    await checkZoom(page, '.shot figcaption button');
    await capture(page, '#input .shot', `input-${width}-${lang}`);
    assert.equal(await page.locator('html').getAttribute('lang'), lang);
    assert.deepEqual(errors, []);
    await checkLayout(page);
    await page.selectOption('#ending', 'C4');
    assert.equal(await page.locator('#phrase output').textContent(), 'C4 · C4 · G4');
    const options = await page.locator('#shape option').allTextContents();
    assert.equal(options.length, 10);
    for (const name of options) {
        await page.selectOption('#shape', name);
        for (const [beat, y] of [
            [4, 164],
            [6, 80],
        ]) {
            await scrub(page, '#beat', beat);
            assert.equal(await page.locator('#pitch').getAttribute('cy'), String(y));
        }
    }
    await scrub(page, '#beat', 5);
    assert.equal(await page.locator('#pitch').getAttribute('cy'), '164'); // Jump
    await page.selectOption('#shape', 'Ease');
    assert.equal(await page.locator('#pitch').getAttribute('cy'), '122');
    await capture(page, '#bend', `curve-${width}-${lang}`);
    await page.click('#bend button');
    await page.waitForFunction(() => Number(document.querySelector('#beat').value) > 5);
    await page.click('#bend button');
    await page.uncheck('#send');
    assert.ok(Number(await page.locator('#send-path').getAttribute('opacity')) < 1);
    await page.check('#send');
    await capture(page, '#route', `mix-${width}-${lang}`);
    await page.click('#route button');
    await page.waitForFunction(
        () => Number(document.querySelector('[data-path=wet]').getAttribute('cx')) > 80,
    );
    await page.locator('#branch button').last().click();
    assert.match(await page.locator('#branch p').textContent(), /E4/);
    await page.selectOption('.language select', lang === 'ko' ? 'en' : 'ko');
    await page.selectOption('.language select', lang);
    await page.goto(url('tutorial'));
    assert.deepEqual(errors, []);
    assert.equal(await page.locator('.lesson').count(), 8);
    await checkLayout(page);
    for (const [button, count] of [['next', 2], ['next', 4], ['back', 2], ['back', 1], ['reset', 0]]) {
        await page.click('#range-' + button);
        const summary = lang === 'ko' ? count + '개 선택' : count + ' selected';
        assert.ok((await page.textContent('#range-summary')).endsWith(summary));
        if (count === 4) await capture(page, '#range-lab', `range-${lang}-${width}`);
    }
    assert.ok(await page.isChecked('#guided'));
    for (const [index, time] of [3, 8, 15, 21, 30, 39, 45, 56].entries()) {
        await scrub(page, '#seek', time);
        const image = page.locator('#lesson-screen svg[data-screen]');
        await checkImages(page, 1);
        assert.equal(await page.locator('#lesson-screen li').count(), 3);
        assert.equal(await image.getAttribute('data-screen'),
            ['file', 'keys', 'channel', 'armed', 'edit', 'length', 'save', 'export'][index]);
        assert.equal(await page.locator('[aria-current=step]').getAttribute('data-step'), String(index));
        assert.ok((await page.locator('#checkpoint').textContent()).length > 12);
        await checkLayout(page);
    }
    assert.match(await page.locator('#timer').textContent(), /1:01/);
    await capture(page, '.studio', `demo-${width}-${lang}`);
    await scrub(page, '#seek', 5.85);
    await page.click('#toggle');
    await page.waitForFunction(() => Number(document.querySelector('#seek').value) === 5.99);
    assert.equal(await page.locator('[aria-current=step]').getAttribute('data-step'), '0');
    await page.click('#toggle');
    await page.waitForSelector('#lesson-2');
    if (width <= 760) {
        await page.waitForSelector('#lesson-picker');
        assert.equal(await page.locator('#lesson-picker').evaluate(el => el.selectedIndex), 1);
    } else {
        await page.waitForSelector('[data-step="1"][aria-current]');
    }
    assert.deepEqual(errors, []);
    console.log(lang, width, 'OK');
    await page.close();
}
// 모바일 목차에서 실습으로 이동한 후 새로 고침과 역방향 링크도 확인한다.
async function verifyNavigation(browser) {
    const page = await browser.newPage({viewport:{width:390,height:800},locale:'ko'});
    page.setDefaultTimeout(6000);
    await page.goto(url('index') + '?lang=ko#perform');
    const picker = page.locator('.contents select');
    await page.waitForFunction(() => document.querySelector('.contents select')?.value === '#perform');
    assert.ok(await picker.isVisible());
    await picker.selectOption('#export');
    await page.waitForFunction(() => location.hash === '#export' &&
        document.querySelector('#export').getBoundingClientRect().top < 110);
    assert.ok(await page.evaluate(() => document.querySelector('#export').getBoundingClientRect().top >=
        document.querySelector('.contents').getBoundingClientRect().bottom));
    await picker.selectOption('#perform');
    await page.click('#perform .lesson-links a:last-child');
    await page.waitForSelector('#lesson-4');
    assert.equal(await page.inputValue('#seek'), '18');
    assert.equal(await page.inputValue('#lesson-picker'), '04 · 첫 음부터 녹음');
    assert.match(await page.getAttribute('#chapter-link', 'href'), /#perform$/);
    await page.selectOption('#lesson-picker', { index:5 });
    await page.waitForSelector('#lesson-6');
    await page.click('#toggle');
    const card = await page.locator('#screen').boundingBox();
    assert.ok(card.y >= 0 && card.y + card.height < 800);
    assert.equal(new URL(page.url()).hash, '#lesson-6');
    await page.reload();
    assert.equal(await page.inputValue('#seek'), '36');
    await page.click('#chapter-link');
    await page.waitForFunction(() => document.querySelector('.contents select')?.value === '#save');
    await page.setViewportSize({width:1280,height:900});
    await page.click('.contents a[href="#edit"]');
    await page.waitForSelector('.contents a[aria-current="location"][href="#edit"]');
    await page.click('#edit .lesson-links a');
    await page.waitForSelector('#lesson-5');
    await page.focus('#range-lab');
    for (const [key, count] of [['ArrowRight',0],['Shift+ArrowRight',2],['Shift+ArrowRight',4],
                                 ['Shift+ArrowRight',4],['Shift+ArrowLeft',2],['Home',0]]) {
        await page.keyboard.press(key);
        assert.equal(await page.locator('#range-lab [data-beat] rect[stroke="#fff4dd"]').count(), count);
    }
    await page.focus('#seek');
    await page.keyboard.press('Shift+ArrowRight');
    assert.equal(await page.locator('#range-lab [data-beat] rect[stroke="#fff4dd"]').count(), 0);
    await page.close();
    console.log('Chapter selection, lesson deep links, mobile playback and range keyboard controls OK');
}

async function verifyProduction(browser) {
    const page = await browser.newPage({viewport:{width:390,height:840}, locale:'ko'});
    page.setDefaultTimeout(5000);
    await page.goto(url('index') + '?lang=ko#studio-1');
    await page.click('#ref-beat a');
    await page.waitForSelector('#try-beat');
    const active = page.locator('.beat-grid [aria-pressed=true]');
    assert.equal(await active.count(), 6);
    await page.click('.beat-grid button');
    assert.equal(await active.count(), 5);
    await page.click('#study-next');
    await page.click('.bench .secondary');
    assert.equal(await active.count(), 13);
    await capture(page, '#studio-course','studio-pulse');
    await page.selectOption('#study-index','12');
    assert.match(await page.innerText('.bench output'), /A 50% .* B 50%/);
    assert.equal(await page.locator('.bench option').count(),10);
    await page.selectOption('.bench select','Ease-in');
    assert.match(await page.innerText('.bench output'), /A 75% .* B 25%/);
    await capture(page, '#studio-course','studio-fade');
    await page.selectOption('.bench select','Jump');
    assert.match(await page.innerText('.bench output'), /B 0%/);
    await scrub(page, '.bench input', 100);
    assert.match(await page.innerText('.bench output'), /B 100%/);
    await page.setViewportSize({width:1280,height:900});
    await page.selectOption('#study-index','18');
    assert.equal(await page.locator('.bench path').count(),3);
    await page.click('.bench button');
    assert.equal(await page.locator('.bench path').count(),4);
    await capture(page, '#studio-course','studio-nodes');
    await page.click('#study-body a');
    await page.waitForSelector('#ref-nodes');
    assert.equal(new URL(page.url()).hash,'#ref-nodes');
    await page.close();
    console.log('21 exercises, drum grid, fade gains, FX routing and cross-links OK');
}

async function verifyLanguages(browser) {
    const page = await browser.newPage({ viewport: { width: 360, height: 800 }, locale: 'zh-TW' });
    const errors = [];
    const catalog = JSON.parse(readFileSync(resolve(__dirname, '../docs/guide/songs.json'), 'utf8'));
    page.on('pageerror', e => errors.push(e.message));
    await page.goto(url('index'));
    assert.equal(await page.locator('html').getAttribute('lang'), 'zh-Hant');
    const languages = await page.locator('.language option').evaluateAll(list =>
        list.slice(1).map(option => option.value));
    assert.equal(languages.length, 26);
    const studies = new Map();
    for (const screen of ['manual', 'tutorial']) {
        assert.equal(new URL(page.url()).pathname, new URL(url('index')).pathname);
        assert.equal(await page.locator('body').getAttribute('data-page'), screen);
        for (const lang of languages) {
            await page.selectOption('.language select', lang);
            const metrics = await page.evaluate(() => ({
                lang: document.documentElement.lang,
                autoLabel: document.querySelector('.language option[value="auto"]').label,
                rtl: document.documentElement.dir === 'rtl',
                overflow: document.documentElement.scrollWidth - innerWidth,
                chapters: document.querySelectorAll('.chapter:not(#samples):not(#demos)').length,
                lessons: document.querySelectorAll('.lesson').length,
                title: document.querySelector('h1')?.textContent.trim(),
                korean: [...document.querySelectorAll('.production li, .production .target, .production nav, .procedure li, .chapter h3, .explanation, .shot li, #directions, #checkpoint, svg text, svg title')]
                    .filter(el => /[가-힣]/.test(el.textContent)).map(el => el.textContent),
            }));
            assert.deepEqual(errors, [], lang);
            const stage = page.locator('.performance-lab');
            const expected = screen === 'manual' ? 9 : 1;
            assert.equal(await stage.locator('article').count(), expected, lang);
            if (screen === 'tutorial') {
                await stage.evaluate(root => {
                    const select = root.querySelector('select');
                    if (select.length !== 9) throw Error('Missing stage 4 lessons');
                    for (const option of select.options) {
                        select.value = option.value;
                        select.dispatchEvent(new Event('change'));
                        const slider = root.querySelector('input');
                        const svg = root.querySelector('svg');
                        const first = svg.innerHTML;
                        slider.value = '85';
                        slider.dispatchEvent(new Event('input'));
                        if (!first || first === svg.innerHTML || /NaN|undefined/.test(svg.innerHTML)
                            || root.scrollWidth > root.clientWidth + 1
                            || (document.documentElement.lang !== 'ko' && /[가-힣]/.test(root.innerText)))
                            throw Error(document.documentElement.lang + ' / ' + option.text);
                    }
                });
                await stage.locator('select').selectOption('7');
                assert.match(await stage.innerText(), /HPSS/);
                await stage.locator('[data-next]').click();
                assert.match(await stage.innerText(), /ArcadeBand/);
                await stage.locator('[data-prev]').click();
                assert.match(await stage.innerText(), /ACE-Step Base/);
            }
            const body = await stage.innerText();
            if (lang !== 'ko') assert.doesNotMatch(body, /[가-힣]/, lang);
            assert.doesNotMatch(body, /undefined|[{}]/, lang);
            assert.ok(await stage.evaluate(el => el.scrollWidth <= el.clientWidth + 1), lang);
            assert.equal(metrics.lang, lang);
            assert.equal(metrics.autoLabel, 'Auto detect', lang + ' ' + screen);
            assert.equal(metrics.rtl, ['ar', 'he', 'ug', 'ur', 'sd'].includes(lang));
            assert.ok(metrics.title, lang);
            assert.equal(metrics.overflow, 0, lang + ' ' + screen);
            if (lang !== 'ko') assert.deepEqual(metrics.korean, [], lang);
            // Steam 공식 웹사이트에서 연결되는 출처가 언어별로 사라지거나 바뀌면 실패한다.
            const credit = page.locator('.hero .music-credit, .practice .music-credit');
            assert.equal(await credit.innerText(), 'ACE Music', lang);
            assert.equal(await credit.getAttribute('href'), 'https://acemusic.ai', lang);
            assert.ok(await credit.isVisible(), lang);
            if (screen === 'manual') {
                assert.equal(metrics.chapters, 17);
                await page.evaluate(() => {
                    const ids = [...document.querySelectorAll('.chapters > section')].map(el => '#' + el.id);
                    const options = [...document.querySelectorAll('.contents select option')];
                    if (ids.length !== options.length || ids.some((id, i) => id !== options[i].value))
                        throw Error('Contents order: ' + document.documentElement.lang);
                    const links = [...document.querySelectorAll('.lesson-links a')];
                    const steps = links.map(el => el.hash).sort();
                    if (steps.length !== 8 || steps.some((hash, i) => hash !== '#lesson-' + (i+1))
                        || links.some(el => !el.innerText.trim() || /undefined/.test(el.innerText)
                            || (document.documentElement.lang !== 'ko' && /[가-힣]/.test(el.innerText))))
                        throw Error('First Light links: ' + document.documentElement.lang);
                });
                assert.equal(await page.locator('.production article').count(), 21);
                // 두 화면 모두 본문을 펼쳐 보여야 한다. 영어 대조본은 별도로 검사한다.
                const texts = await page.locator('.production .study-text').evaluateAll(nodes =>
                    nodes.map(el => el.offsetHeight && el.scrollWidth <= el.clientWidth ? el.textContent : ''));
                assert.equal(texts.length, 21, lang);
                const units = await page.locator('.production .study-text bdi').evaluateAll(nodes =>
                    nodes.map(n => n.getClientRects().length === 1 ? n.textContent : ''));
                for (const unit of ['256 MiB', 'IN 1', '120 BPM', '24 dB'])
                    assert.ok(units.includes(unit), lang + ' split unit ' + unit);
                assert.ok(texts.every(s => s && !/[{}]|undefined/.test(s)), lang);
                if (lang !== 'ko') assert.doesNotMatch(texts.join(' '), /[가-힣]/, lang);
                assert.equal(await page.locator('.production details.parallel').count(),
                    ['ain', 'nan', 'qya'].includes(lang) ? 21 : 0, lang);
                for (const token of ['F♯2', '960', 'C/E', 'Ease-in', '75%', '256 MiB', 'CLAP', '24 dB'])
                    assert.ok(texts.join(' ').includes(token), lang + ' ' + token);
                studies.set(lang, texts);
                const cards = page.locator('#song-downloads a[download]');
                const rows = await cards.evaluateAll(links => links.map(a => [
                    a.href.split('/').pop(), a.querySelector('small').firstChild.textContent,
                    a.scrollWidth > a.clientWidth
                ]));
                assert.deepEqual(rows, Object.keys(catalog.titles).map(file =>
                    [file, catalog.locales[lang][file], false]), lang);
                await checkLayout(page);
                assert.equal(await credit.getAttribute('href'),
                    await page.locator('#model-setup h4 a').getAttribute('href'), lang);
                const setup = page.locator('#model-setup');
                assert.ok(await setup.isVisible(), lang);
                assert.equal(await setup.locator('ol').count(), 2);
                assert.equal(await setup.locator('a[href$="/LICENSE"]').count(), 2);
                assert.doesNotMatch(await setup.textContent(), /undefined|null/);
                await page.evaluate(checkScreenGeometry);
                const prose = await page.locator('.explanation').allTextContents();
                assert.equal(prose.length, 75, lang);
                assert.ok(prose.every(s => s && !/[{}]|undefined/.test(s)), lang);
                // 요약이나 캡션 대신 본문 자체에 수치와 실습 예시가 남아 있어야 한다.
                const body = prose.join(' ');
                for (const token of ['44,100 /* Hz */ / 2', '0b100', '0x10', 'Ctrl+Shift+S',
                    '<8>', '<8.5>', '4.250', 'get_ai_status', 'compose_by_ai', 'dBTP', '128'])
                    assert.ok(body.includes(token), lang + ' ' + token);
                assert.ok((await page.locator('#song .shot li').last().textContent()).includes('<8.5>'), lang);
                if (!['ko','en'].includes(lang)) {
                    const sections = await page.locator('.procedure').allTextContents();
                    assert.equal(sections.length, 75, lang);
                    assert.ok(sections.every(s => s && !/[{}@]|undefined|\$\w+/.test(s)), lang);
                    const companions = page.locator('.chapter .explanation ~ details.parallel');
                    if (['ain', 'qya', 'nan'].includes(lang)) {
                        assert.ok(await companions.count() >= 75);
                        await companions.first().locator('summary').click();
                        assert.ok(await companions.first().locator('p').isVisible());
                    } else assert.equal(await companions.count(), 0);
                }
            }
            else {
                assert.equal(metrics.lessons, 8);
                await page.evaluate(expected => {
                    const select = document.getElementById('study-index');
                    if (select.length !== 21) throw Error('course length');
                    for (const option of select.options) {
                        select.value = option.value;
                        select.dispatchEvent(new Event('change'));
                        const text = document.querySelector('#study-body').innerText;
                        const note = document.querySelector('#study-body .study-text');
                        if (!note?.offsetHeight || note.scrollWidth > note.clientWidth ||
                            note.textContent !== expected[select.selectedIndex] ||
                            document.documentElement.scrollWidth > innerWidth ||
                            (document.documentElement.lang !== 'ko' && /[가-힣]/.test(text)) ||
                            /undefined|[{}]/.test(text) || !text.includes('✓'))
                            throw Error(document.documentElement.lang + ' / ' + option.text + ' / ' + text);
                    }
                }, studies.get(lang));
                // 녹음 대기와 편집 전 화면은 실습에서만 나온다.
                for (const time of [21, 30]) await page.evaluate(checkScreenGeometry, time);
                // 각 언어의 여덟 단계가 바뀔 때마다 지시문·캡처·확인 문구를 함께 검증한다.
                await page.evaluate(() => {
                    const seek = document.querySelector('#seek');
                    for (const [step, time] of [3, 8, 15, 21, 30, 39, 45, 56].entries()) {
                        seek.value = time;
                        seek.dispatchEvent(new Event('input'));
                        const picker = document.querySelector('#lesson-picker');
                        if (picker.selectedIndex !== step || !picker.value.endsWith(document.querySelector('#lesson-title').textContent)
                            || !document.querySelector('#lesson-' + (step+1))) throw Error('Lesson selector ' + step);
                        const directions = document.querySelector('#directions').textContent;
                        const examples = ['first-light.amm', 'C4', 'Bell keys', 'Q', '2.5',
                            'my-first-take.amm', 'my-first-take.amr', 'my-first-take.wav'];
                        const explanations = [directions, document.querySelector('#checkpoint').textContent,
                            ...Array.from(document.querySelectorAll('#lesson-screen li, #lesson-screen svg text, #lesson-screen svg title, #screen text'), el => el.textContent)];
                        const companion = document.querySelector('#parallel-step .parallel');
                        if (['ain', 'nan', 'qya'].includes(document.documentElement.lang)
                            && !companion?.textContent.includes(examples[step])) throw Error('comparison ' + step);
                        if (!directions.includes(examples[step]) ||
                            explanations.some(text => !text || /[{}]|undefined/.test(text)
                                || (document.documentElement.lang !== 'ko' && /[가-힣]/.test(text)))
                            || !document.querySelector('#checkpoint').textContent
                            || document.querySelectorAll('#lesson-screen li').length !== 3
                            || !document.querySelector('#lesson-screen svg[data-screen]')
                            || document.documentElement.scrollWidth > innerWidth)
                            throw Error(document.documentElement.lang + ' step ' + step);
                    }
                });
            }
        }
        await page.click('#mast nav a:not([aria-current])');
        await page.waitForSelector('html[lang=qya] .language select');
    }
    for (let i = 0; i < 21; ++i) {
        assert.equal(new Set([...studies.values()].map(rows => rows[i])).size, languages.length,
            'Repeated study translation ' + (i + 1));
    }
    await page.selectOption('.language select', 'auto');
    assert.equal(await page.locator('html').getAttribute('lang'), 'zh-Hant');
    await page.close();
    console.log('26 languages × manual/tutorial, 360px, RTL, automatic detection and navigation OK');
}
(async () => {
    const browser = await chromium.launch({ executablePath: process.argv[4] });
    try {
        await verifyNavigation(browser);
        await verifyProduction(browser);
        await verifyLanguages(browser);
        await verifyPreview(browser);
        await verifyVideos(browser);
        for (const lang of ['ko', 'en']) {
            for (const width of [1280, 390]) await verify(browser, lang, width);
        }
    } finally {
        await browser.close();
    }
})().catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
