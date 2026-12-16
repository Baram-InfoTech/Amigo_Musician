// Unity Web does not drive streaming AudioClip callbacks. Pull from the same
// decoder on the browser main thread so transport calls and rendering serialize.
mergeInto(LibraryManager.library, {
  $AmmAudio: {
    ctx: null, nodes: {}, next: 1, wake: null,
    context: function () {
      if (!this.ctx) {
        this.ctx = new (window.AudioContext || window.webkitAudioContext)();
        this.wake = function () { AmmAudio.ctx.resume().catch(function () {}); };
        window.addEventListener('pointerdown', this.wake);
        window.addEventListener('keydown', this.wake);
      }
      return this.ctx;
    }
  },
  AmmWebSampleRate__deps: ['$AmmAudio'],
  AmmWebSampleRate: function () { return AmmAudio.context().sampleRate; },
  AmmWebAttach__deps: ['$AmmAudio', 'amm_render', 'malloc'],
  AmmWebAttach: function (handle) {
    var ctx = AmmAudio.context();
    var frames = 1024;
    var node = ctx.createScriptProcessor(frames, 0, 2);
    var pcm = _malloc(frames * 8);
    if (!pcm) return 0;
    node.onaudioprocess = function (event) {
      _amm_render(handle, pcm, frames);
      var left = event.outputBuffer.getChannelData(0);
      var right = event.outputBuffer.getChannelData(1);
      var base = pcm >>> 2;
      for (var i = 0; i < frames; ++i) {
        left[i] = HEAPF32[base + i * 2];
        right[i] = HEAPF32[base + i * 2 + 1];
      }
    };
    node.connect(ctx.destination);
    var id = AmmAudio.next++;
    AmmAudio.nodes[id] = {node: node, pcm: pcm};
    return id;
  },
  AmmWebDetach__deps: ['$AmmAudio', 'free'],
  AmmWebDetach: function (id) {
    var entry = AmmAudio.nodes[id];
    if (entry) {
      entry.node.onaudioprocess = null;
      entry.node.disconnect();
      _free(entry.pcm);
      delete AmmAudio.nodes[id];
    }
    if (AmmAudio.ctx && !Object.keys(AmmAudio.nodes).length) {
      window.removeEventListener('pointerdown', AmmAudio.wake);
      window.removeEventListener('keydown', AmmAudio.wake);
      AmmAudio.ctx.close().catch(function () {});
      AmmAudio.ctx = null;
    }
  }
});
