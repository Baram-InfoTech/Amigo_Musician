'use strict';

importScripts('vendor/zip-core-2.25.1.min.js','vendor/fzstd-0.1.1.js','ami-flac.js','instrument-bank.js');

let bank;
self.onmessage = async ({data}) => {
  try {
    if (data.file) {
      bank = await InstrumentBank.read(data.file);
      self.postMessage({choices:bank.choices});
    } else {
      let last = 0;
      const bundle = await bank.pack(data.roots,(done,total) => {
        if (done === total || performance.now()-last > 100) {
          self.postMessage({done,total});
          last = performance.now();
        }
      });
      self.postMessage({bundle});
    }
  } catch (error) { self.postMessage({error:error.message}); }
};
