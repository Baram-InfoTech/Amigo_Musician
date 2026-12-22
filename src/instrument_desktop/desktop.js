// Adapter for the shared instrument surface in a desktop browser.
(() => {
    const socket = new WebSocket('ws://' + location.host + '/bridge');
    function send(action, args) {
        if (socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify({action, args}));
        else if (action === 'connect' || action === 'request') window.linkState(false, '인스트루먼트를 다시 실행하세요.');
    }
    window.Amigo = {
        photo: () => document.getElementById('browserPhoto').click(),
        setPlaying: () => {},
        discover: enabled => send('discover', [enabled]),
        requestStudio: address => send('request', [address]),
        connect: (address, pin) => send('connect', [address, pin]),
        disconnect: () => send('disconnect', []),
        send: frame => send('note', [frame])
    };
    socket.onopen = () => window.resumeDiscovery?.();
    socket.onmessage = ({data}) => {
        const [event, ...args] = JSON.parse(data);
        if (event === 'studios') window.studiosFound(...args);
        if (event === 'approval') window.waitForApproval(...args);
        if (event === 'retry') window.linkRetry(...args);
        if (event === 'live') window.liveFrame(...args);
        if (event === 'link') window.linkState(...args);
    };
    socket.onclose = () => window.linkState?.(false, '뮤지션 연결을 사용하려면 인스트루먼트를 다시 실행하세요.');
    window.addEventListener('keydown', e => {
        if (e.key === 'Escape' && !document.querySelector('dialog[open]') && window.goBack?.()) e.preventDefault();
    });
})();
