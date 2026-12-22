// 데스크톱과 Android가 공유하는 연주면을 점검한다. 실제 장치로 메시지를 보내지 않는다.
const { chromium } = require('playwright');
const { pathToFileURL } = require('node:url');
const { resolve } = require('node:path');
const assert = require('node:assert/strict');
const surfaceUrl = pathToFileURL(resolve('android/assets/index.html')).href;

async function checkRotation(browser, mobile) {
    // 터치가 되는 PC도 세로 창에서는 악기를 정방향으로 표시해야 한다.
    const page = await browser.newPage({ hasTouch: true, viewport: { width: 1168, height: 1200 } });
    page.setDefaultTimeout(5000);
    try {
        await page.addInitScript(isMobile => {
            window.messages = [];
            window.Amigo = { setPlaying() {}, send: value => messages.push(value) };
            if (isMobile) window.Amigo.autoRotateSurface = () => true;
        }, mobile);
        await page.goto(surfaceUrl);
        await page.evaluate(() => {
            linkState(true, '+surface Phone 1');
            open(stock('drums'));
        });
        await page.waitForFunction(() => img.naturalWidth && pad.clientWidth > 0);
        for (const [width, height] of [[1168, 1200], [820, 420], [420, 820]]) {
            await page.setViewportSize({ width, height });
            const turned = mobile && height > width;
            const ratio = turned ? 2 / 3 : 3 / 2;
            // 창 방향이 바뀌어도 사진 비율은 같을 수 있다. ResizeObserver가 반영한 크기까지 기다린다.
            await page.waitForFunction(expected => {
                const box = pad.getBoundingClientRect();
                return Math.abs(box.width - Math.min(innerWidth, innerHeight * expected)) < 1 &&
                    Math.abs(box.height - Math.min(innerHeight, innerWidth / expected)) < 1;
            }, ratio);
            const box = await page.locator('#pad').boundingBox();
            assert.ok(Math.abs(2 * box.x + box.width - width) < 1);
            assert.ok(Math.abs(2 * box.y + box.height - height) < 1);
            // 같은 심벌을 실제 화면 좌표로 눌러 회전과 입력 좌표 변환을 함께 검사한다.
            await page.evaluate(() => { messages.length = 0; });
            const [x, y] = turned ? [0.76, 0.2] : [0.2, 0.24];
            await page.touchscreen.tap(box.x + box.width * x, box.y + box.height * y);
            assert.match(await page.evaluate(() => messages[0]), /^NOTE \d+ 42 /);
        }
        for (const [kind, edit] of [['drums', true], ['keys', false]]) {
            await page.evaluate(async ([kind, edit]) => {
                open(stock(kind), edit);
                await img.decode();
                resize();
            }, [kind, edit]);
            assert.equal(await page.locator('#photoFrame.turned').count(), 0);
        }
    } finally {
        await page.close();
    }
}

async function checkLivePads(browser) {
    const page = await browser.newPage({hasTouch:true, viewport:{width:360,height:710}, locale:'ko-KR'});
    page.setDefaultTimeout(5000);
    try {
        await page.addInitScript(() => {
            window.framesSent = [];
            window.Amigo = {setPlaying(){}, send:x=>framesSent.push(x), tapFeedback(){}};
        });
        await page.goto(surfaceUrl);
        await page.evaluate(()=>linkState(true,'+surface +live Phone 2'));
        await page.tap('#liveOpen');
        const board = {revision:22,beat:6.75,bpm:120,tracks:[[0,'Drums',80],[1,'Bass',40]],scenes:['Intro'],cells:[[0,0,'<img>',1],[0,1,'Bass',2]],all:true};
        const send = frame => page.evaluate(s=>liveFrame(s),JSON.stringify(frame));
        await send(board);
        assert.equal(await page.locator('#liveGrid img').count(),0);
        assert.equal(await page.locator('[data-state="1"]').textContent(),'<img>');
        assert.equal(await page.locator('[data-volume="1"]').inputValue(),'40');
        await page.tap('[data-pad="0/1"]');
        await page.tap('button.liveScene');
        await page.tap('.liveAll');
        await page.evaluate(()=>{
            const f=document.querySelector('[data-volume="0"]');
            f.value=36;
            f.dispatchEvent(new Event('input'));
        });
        assert.deepEqual(await page.evaluate(()=>framesSent.slice(-5)),['LIVE ON','LIVE 22 0 1','LIVE 22 0 -','LIVE 22 - -','LIVE 22 GAIN 0 36']);
        await page.evaluate(()=>linkRetry('오류'));
        assert.equal(await page.locator('[data-pad]').count(),0);
        await page.evaluate(()=>linkState(true,'+surface +live Phone 3'));
        assert.deepEqual(await page.evaluate(()=>framesSent.slice(-2)),['LIVE ON','SURFACE none']);
        await page.setViewportSize({width:640,height:360});
        await send({...board,revision:23,all:false,tracks:board.tracks.slice(1),cells:[[0,1,'Bass',3]]});
        assert.equal(await page.locator('.liveAll, button.liveScene').count(),0);
        await page.tap('[data-state="3"]');
        await page.tap('#liveClose');
        await page.waitForFunction(() => framesSent.at(-1) === 'LIVE OFF');
        assert.deepEqual(await page.evaluate(()=>framesSent.slice(-2)),['LIVE 23 0 1','LIVE OFF']);
    } finally { await page.close(); }
}

(async () => {
    const browser = await chromium.launch({ executablePath: process.argv[2] });
    try {
        await checkLivePads(browser);
        await checkRotation(browser, false);
        await checkRotation(browser, true);
        const page = await browser.newPage({ locale: "ko-KR", viewport: { width: 820, height: 420 } });
        page.setDefaultTimeout(5000);
        const errors = [];
        page.on('pageerror', (e) => errors.push(e.message));
        await page.goto(surfaceUrl);
        await page.evaluate(() => {
            window.messages = [];
            window.Amigo = { setPlaying() {}, send: (value) => messages.push(value) };
            linkState(true, '+surface Phone 1');
            open(stock('keys'));
        });
        await page.waitForFunction(() => img?.naturalWidth > 0);
        const result = await page.evaluate(async () => {
            const displayed = () => document.getElementById('playedNotes').textContent;
            const press = (id, role, key) => {
                const index = current.zones.findIndex(
                    (z) => z.role === role && (key == null || key === z.key),
                );
                const r = current.zones[index];
                trigger(id, index, r.x + r.w / 2, r.y + r.h / 2, { pointerType: 'mouse' }, true);
            };
            press(1, 'note', 72);
            press(2, 'note', 60);
            press(3, 'note', 60);
            const states = [displayed()];
            release(2);
            states.push(displayed());
            release(3);
            release(1);
            press(4, 'octave-up');
            states.push(displayed());
            release(4);
            press(5, 'note', 60);
            states.push(displayed());
            release(5);
            await new Promise((resolve) => setTimeout(resolve, 330));
            const faded = flashes.length === 0 && effectFrame === 0;
            open(stock('wind'));
            press(6, 'breath');
            states.push(displayed());
            press(7, 'hole');
            states.push(displayed());
            release(7);
            states.push(displayed());
            cancelTouches();
            states.push(displayed());
            open(stock('drums'));
            for (const key of [36, 38, 42, 45]) {
                press(1000000000 + key, 'note', key);
                release(1000000000 + key);
            }
            return { states, faded, messages };
        });
        assert.deepEqual(errors, []);
        assert.deepEqual(result.states, ['C4 · C5', 'C4 · C5', '옥타브 +1', 'C5', 'C5', 'A♯4', 'C5', '']);
        assert.equal(result.faded, true);
        assert.deepEqual(result.messages, [
            'SURFACE none',
            'SURFACE keys',
            'NOTE 1 72 0.80000000',
            'NOTE 2 60 0.80000000',
            'NOTE 3 60 0.80000000',
            'UP 2',
            'UP 3',
            'UP 1',
            'NOTE 5 72 0.80000000',
            'UP 5',
            'SURFACE wind',
            'CTRL 2 0.50000000',
            'NOTE 9000000 72 0.80000000',
            'UP 9000000',
            'NOTE 9000000 70 0.80000000',
            'UP 9000000',
            'NOTE 9000000 72 0.80000000',
            'UP 9000000',
            'SURFACE drums 36 38 42 45',
            'NOTE 1000000036 36 0.80000000',
            'UP 1000000036',
            'NOTE 1000000038 38 0.80000000',
            'UP 1000000038',
            'NOTE 1000000042 42 0.80000000',
            'UP 1000000042',
            'NOTE 1000000045 45 0.80000000',
            'UP 1000000045',
        ]);
        await page.evaluate(() => {
            window.Amigo.discover = () => {};
            linkRetry('연결 확인 · 응답 시간 초과', 2);
        });
        await page.click('#linkAlert');
        assert.match(await page.textContent('#approvalStatus'), /다시 시도 2/);
        await page.evaluate(() => linkState(false, '재연결 시간 초과 · PC 접속 실패'));
        await page.click('#closePair');
        await page.click('#linkAlert');
        assert.match(await page.textContent('#linkIssue'), /PC 접속 실패/);
        await page.evaluate(() => linkState(true, '+surface Phone 2'));
        assert.equal(await page.evaluate(() => messages.at(-1)), 'SURFACE drums 36 38 42 45');
        assert.equal(await page.evaluate(() => connName), 'Phone 2');
        assert.deepEqual(await page.evaluate(() => {
            messages.length = 0;
            goBack();
            open(stock('strings'));
            linkState(true, 'Phone 3');
            open(stock('keys'));
            return messages;
        }), ['SURFACE none', 'SURFACE strings']);
        assert.equal(await page.isVisible('#linkAlert'), false);
        assert.equal(await page.isVisible('#pair'), false);
        await page.evaluate(() => {
            linkState(true, '+surface Phone 3');
            messages.length = 0;
            open(stock('keypad'));
        });
        await page.waitForFunction(() => img.naturalWidth > 0);
        const padBox = await page.locator('#pad').boundingBox();
        const padMove = (x, y) => page.mouse.move(padBox.x + x * padBox.width, padBox.y + y * padBox.height);
        for (const [x, y] of [[0.1,0.25],[0.47,0.7],[0.47,0.7]]) {
            await padMove(x,y);
            await page.mouse.down();
            await page.mouse.up();
        }
        await padMove(0.87,0.5);
        await page.mouse.down();
        await padMove(0.5,0.01);
        await page.mouse.up();
        const padEvents = await page.evaluate(() => messages);
        assert.deepEqual(padEvents.slice(0,5),['SURFACE keypad','KEYPAD 1 press 1','KEYPAD 1 press 0','KEYPAD 7 toggle 1','KEYPAD 7 toggle 0']);
        assert.match(padEvents[5], /^KEYPAD 9 fader 0[.]5/);
        assert.equal(padEvents.at(-1),'KEYPAD 9 fader 1');
        await page.evaluate(() => {open(stock('keypad'),true);select(0);});
        await page.selectOption('#padRole','toggle');
        await page.evaluate(() => padValues.set(1, 1));
        await page.fill('#padLabel','시험');
        assert.equal(await page.evaluate(() => padValues.get(1)), 1);
        await page.click('#copy');
        assert.deepEqual(await page.evaluate(() => {
            const r=current.zones.at(-1);return [r.key,r.label,r.role];
        }),[10,'시험','toggle']);
        // 삭제한 패드 번호를 다시 써도 첫 번째 누름이 생략되면 안 된다.
        await page.evaluate(() => padValues.set(10, 1));
        await page.click('#remove');
        await page.click('#rect');
        assert.deepEqual(await page.evaluate(() => [current.zones.at(-1).key, padValues.has(10)]), [10, false]);
        assert.deepEqual(errors, []);
        console.log('Instrument surface OK');
    } finally {
        await browser.close();
    }
})().catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
