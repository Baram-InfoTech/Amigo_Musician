// 매뉴얼은 모든 실습을 펼치고 튜토리얼은 같은 본문과 조작 가능한 모식도를 한 단계씩 보여 준다.
const PerformanceLab = (() => {
    const order = [1, 2, 3, 4, 9, 5, 6, 7, 8];
    const codes = ['4-A','4-B.1','4-B.2','4-C','4-D','4-E','4-F','4-G','4-H'];
    const escape = s => s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;');
    const units = new RegExp(String.raw`${handbook.stemModel}(?: Base)?|Disco Shark|SHA-256|stage\.amm|[0-9]+/[0-9]+|[0-9]+ ms|0\.[67]`, 'g');
    const text = s => escape(s).replace(units, '<bdi dir="ltr">$&</bdi>');
    const title = i => `<bdi>${codes[order.indexOf(i)]}</bdi> · ${text(Guide.performance[i][0])}`;
    const heading = () => text(Guide.performance[0][0]);
    const nav = () => `<a href="#performance">${Guide.icon('play')}${heading()}</a>`;
    function article(i, interactive) {
        const [,summary,action,result] = Guide.performance[i];
        const target = interactive ? Guide.link('index.html','#learn-'+i) : Guide.link('tutorial.html','#practice-'+i);
        const modes = i === 7 ? `<p dir="ltr"><bdi>${handbook.stemModel} + STFT / HPSS</bdi> · <bdi>${handbook.stemModel}</bdi></p>
            <p dir="ltr"><bdi>${text(Guide.word('드럼'))}</bdi> / <bdi>${text(Guide.word('베이스'))}</bdi> · ${handbook.stemModel} (&lt; −80 dBFS / Δ &lt; −40 dB) → HPSS</p>` : '';
        const api = i === 9 ? `<pre dir="ltr"><code>Godot   music.set_music_state("Battle", 4.0)
Unity   player.SetMusicState("Battle", 4);
Unreal  Song-&gt;SetMusicState(TEXT("Battle"), 4.0);</code></pre>` : '';
        return `<article id="learn-${i}"><h3><a href="${target}">${title(i)} ↗</a></h3>
            <p>${text(summary)}</p>${api}${modes}<ol><li>${text(action)}</li><li>${text(result)}</li></ol>
            ${Guide.comparison(...handbook.performance.en[i].slice(1))}</article>`;
    }
    function manual() {
        return `<section class="performance-lab" id="performance"><h2>${heading()}</h2>
            ${order.map(i => article(i,false)).join('')}</section>`;
    }
    function course() {
        const [,next,prev,replay] = Guide.performance[0];
        return `<section class="performance-lab" id="performance"><h2>${heading()}</h2>
            <div class="stage-tools"><button type="button" data-prev>${text(prev)}</button>
            <select aria-label="${heading()}">${order.map(i=>`<option value="${i}">${codes[order.indexOf(i)]} · ${escape(Guide.performance[i][0])}</option>`).join('')}</select>
            <button type="button" data-next>${text(next)}</button></div>
            <div class="stage-model" dir="ltr"><svg viewBox="0 0 352 94" aria-hidden="true"></svg>
            <input type="range" min="0" max="100" value="0" aria-label="${escape(Guide.word('시간'))}">
            <button type="button" dir="auto">${text(replay)}</button></div>
            <div class="stage-reading" aria-live="polite"></div></section>`;
    }
    // 시간축은 모든 언어에서 왼쪽에서 오른쪽으로 진행한다. 재생과 스크럽은 같은 그림을 쓴다.
    function picture(i,t) {
        const mint='#8ee6c8', gold='#ffbd64', gray='#695876', paper='#fff9ec';
        const box=(x,y,w,h,c)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="4" fill="${c}"/>`;
        const line=(d,c)=>`<path d="${d}" fill="none" stroke="${c}" stroke-width="3"/>`;
        const label=(x,y,s)=>`<text x="${x}" y="${y}" font-size="12" fill="${paper}">${s}</text>`;
        const repeat=(n,f)=>Array.from({length:n},(_,k)=>f(k)).join('');
        const x=16+320*t;
        if(i===1) return [4,2].map((n,r)=>label(8,31+r*42,r?'6/8':'4/4')+
            repeat(n,k=>box(52+286*k/n,14+r*42,286/n-9,24,k===Math.min(n-1,Math.floor(t*n))?(k?mint:gold):gray))).join('');
        if(i===2||i===4) return repeat(12,k=>box(16+54*(k%6),12+38*Math.floor(k/6),48,31,
            i===4?(k%6===2?(k===2+6*Number(t>=.5)?mint:gold):gray):((k<6)===(t<.5)?mint:gray)))+
            box(i===4?124:16+Math.min(5,Math.floor(6*t))*54,t<.5?38:76,48,5,gold);
        if(i===3) return repeat(16,k=>box(16+k*20,16+(k%4)*15,17,10, k/16>t?gray:k<8?mint:gold))+box(x,8,2,78,paper);
        if(i===5||i===9) return label(16,16,'Explore')+label(288,16,'Battle')+
            line('M16 30H112C176 30 176 80 240 80H336',mint)+line('M16 80H112C176 80 176 30 240 30H336',gold)+box(x,20,2,68,paper);
        if(i===6) return repeat(4,k=>box(16+k*80,[52,27,40,16][k],77,14,gray))+
            line('M16 59'+repeat(80,k=>' L'+(16+k*4)+' '+([59,34,47,23][Math.floor(k/20)]+Math.sin(k)*4+(1-t)*13)),mint);
        if(i===7) return repeat(48,k=>box(11+k*7,44-(k%6?3:32)*t,5,(k%6?3:32)*t,gold))+
            line('M12 65'+repeat(81,k=>' L'+(12+k*4)+' '+(65+Math.sin(k*.62)*13*t)),mint);
        return ['AML','AMM','AMI'].map((s,k)=>box(12+k*115,26,94,42,t>=k/3?mint:gray)+
            `<text x="${41+k*115}" y="53" fill="#21182c">${s}</text>`+(k<2?label(109+k*115,51,'→'):'')).join('');
    }
    function bind() {
        const root=document.querySelector('.performance-lab');
        const select=root.querySelector('select'), slider=root.querySelector('input'), svg=root.querySelector('svg');
        const prev=root.querySelector('[data-prev]'), next=root.querySelector('[data-next]');
        let frame;
        function paint() { svg.innerHTML=picture(Number(select.value),slider.valueAsNumber/100); }
        function show(k,remember=true) {
            cancelAnimationFrame(frame);
            select.selectedIndex=k;
            prev.disabled=k===0;
            next.disabled=k===order.length-1;
            root.querySelector('.stage-reading').innerHTML=article(order[k],true);
            slider.value=0;
            paint();
            if(remember) { try { history.replaceState(null,'','#practice-'+order[k]); } catch {} }
        }
        prev.onclick=()=>show(select.selectedIndex-1);
        next.onclick=()=>show(select.selectedIndex+1);
        select.onchange=()=>show(select.selectedIndex);
        slider.oninput=()=>{ cancelAnimationFrame(frame); paint(); };
        root.querySelector('.stage-model button').onclick=()=>{
            cancelAnimationFrame(frame);
            const start=performance.now();
            function update(now) {
                if(!root.isConnected) return;
                slider.value=Math.min(100,(now-start)/40);
                paint();
                if(now-start<4000) frame=requestAnimationFrame(update);
            }
            frame=requestAnimationFrame(update);
        };
        const k=order.findIndex(i=>location.hash==='#practice-'+i);
        show(Math.max(0,k),false);
        if(k>=0) root.scrollIntoView();
    }
    return {nav,manual,course,bind};
})();
