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

async function checkZoom(page, trigger) {
    const modal = page.locator('dialog.shot-zoom');
    await page.locator(trigger).first().click();
    const image = modal.locator('svg');
    const initial = await image.boundingBox();
    assert.ok(initial && initial.width > 0);
    await image.click();
    assert.ok((await image.boundingBox()).width > initial.width);
    assert.equal(await image.locator('[id]').count(), 0);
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
    assert.equal(await page.locator('#demos video').count(), 1);
    assert.match(await page.locator('#demo-player h3').textContent(), /Amigo Player/);
    assert.ok(Math.abs((await page.locator('#demo-player').boundingBox()).y) < 60);
    assert.deepEqual(requests, []);
    const playable = await page.evaluate(() =>
        !!document.createElement('video').canPlayType('video/mp4; codecs="avc1.640032, mp4a.40.2"'));
    for (const app of ['Player']) {
        const article = page.locator('#demo-' + app.toLowerCase());
        const video = article.locator('video');
        const src = 'videos/Amigo' + app + '.mp4';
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
        if (!playable) continue;
        await video.evaluate(v => { v.muted = true; });
        await article.locator('button').click();
        await page.waitForFunction(name => {
            const v = document.querySelector('video[data-app="' + name + '"]');
            return v.currentTime > 0 && v.videoWidth > 0;
        }, app);
        assert.equal(await page.locator('#demos video').evaluateAll(vs => vs.filter(v => !v.paused).length), 1);
        await video.evaluate(v => { v.currentTime = v.duration - 10; });
        await page.waitForFunction(name => {
            const v = document.querySelector('video[data-app="' + name + '"]');
            return !v.seeking && v.currentTime > v.duration - 11;
        }, app);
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
    await page.waitForSelector('[data-step="1"][aria-current]');
    assert.deepEqual(errors, []);
    console.log(lang, width, 'OK');
    await page.close();
}
(async () => {
    const browser = await chromium.launch({ executablePath: process.argv[4] });
    try {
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
