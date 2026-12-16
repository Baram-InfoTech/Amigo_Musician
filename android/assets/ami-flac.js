'use strict';

// AMI 전용 FLAC 판독기. RFC 9639 §8~9에 따라 프레임을 순서대로 읽는다.
// JS 비트 연산은 32비트이므로, 스테레오 차분(최대 33비트)과 LPC 누산에는 Number를 쓴다.
const AmiFlac = (() => {
  function check(ok, message = '잘못된 FLAC 프레임입니다') {
    if (!ok) throw new Error(message);
  }

  class Reader {
    constructor(bytes) { this.bytes = bytes; this.pos = 0; this.used = 0; }
    read(count) {
      let n = 0;
      while (count) {
        check(this.pos < this.bytes.length, '잘린 FLAC 데이터입니다');
        const take = Math.min(count, 8 - this.used);
        this.used += take;
        n = n * (1 << take) + ((this.bytes[this.pos] >> (8 - this.used)) & ((1 << take) - 1));
        if (this.used === 8) { this.used = 0; this.pos++; }
        count -= take;
      }
      return n;
    }
    signed(bits) {
      const n = this.read(bits);
      return n >= 2 ** (bits - 1) ? n - 2 ** bits : n;
    }
    unary() {
      let n = 0;
      while (this.pos < this.bytes.length) {
        const byte = this.bytes[this.pos] & (255 >>> this.used);
        if (byte) {
          const zeros = Math.clz32(byte) - 24 - this.used;
          this.read(zeros + 1);
          return n + zeros;
        }
        n += 8 - this.used;
        this.used = 0;
        this.pos++;
      }
      throw new Error('잘린 FLAC 잔차입니다');
    }
  }

  const crc16 = Array.from({length:256}, (_,n) => {
    let crc = n << 8;
    for (let bit=0; bit<8; bit++) crc = (crc<<1) ^ ((crc&0x8000) ? 0x8005 : 0);
    return crc & 0xffff;
  });
  const rates = [0,88200,176400,192000,8000,16000,22050,24000,32000,44100,48000,96000];
  const fixed = [[], [1], [2,-1], [3,-3,1], [4,-6,4,-1]];

  function header(r, sample, bits, frame, written) {
    const start = r.pos;
    check(r.read(15) === 0x7ffc);
    const variable = r.read(1), block = r.read(4), rate = r.read(4);
    const mode = r.read(4), depth = r.read(3);
    check(block && rate !== 15 && mode <= 10 && !r.read(1));
    check((mode < 8 ? mode+1 : 2) === sample.channels &&
          [bits,8,12,0,16,20,24,32][depth] === bits, 'FLAC 채널 또는 비트 깊이 불일치');

    // 고정 블록은 프레임 번호, 가변 블록은 첫 샘플 위치를 UTF-8 유사 형식으로 기록한다.
    const prefix = r.read(8), size = Math.clz32((~prefix & 255) << 24);
    check(size !== 1 && size <= (variable ? 7 : 6));
    let number = size ? prefix & (127 >> size) : prefix;
    for (let i=1; i<size; i++) {
      check(r.read(2) === 2);
      number = number * 64 + r.read(6);
    }
    check(number === (variable ? written : frame), 'FLAC 프레임 순서 불일치');
    const count = block === 1 ? 192 : block <= 5 ? 576 << (block-2) :
      block <= 7 ? r.read(block === 6 ? 8 : 16) + 1 : 256 << (block-8);
    const hz = !rate ? sample.rate : rate < 12 ? rates[rate] :
      rate === 12 ? r.read(8)*1000 : r.read(16)*(rate === 14 ? 10 : 1);
    check(hz === sample.rate && count <= 65535);
    let crc = 0;
    for (let i=start; i<r.pos; i++) {
      crc ^= r.bytes[i];
      for (let j=0; j<8; j++) crc = ((crc<<1) ^ ((crc&128) ? 7 : 0)) & 255;
    }
    check(r.read(8) === crc, 'FLAC 헤더 CRC 오류');
    return {count, mode};
  }

  // 첫 파티션의 앞쪽은 이미 읽은 초기값이다. 나머지는 Rice 부호 또는 원시 잔차로 복원한다.
  function predict(r, out, order, coefficients, shift) {
    const width = r.read(2)+4, partitions = 1 << r.read(4);
    const length = out.length / partitions, divisor = 2 ** shift;
    check(width <= 5 && Number.isInteger(length) && length >= order);
    for (let p=0, i=order; p<partitions; p++) {
      const k = r.read(width), raw = k === (1 << width)-1;
      const rawBits = raw ? r.read(5) : 0, scale = 2 ** k;
      for (; i<(p+1)*length; i++) {
        let residual;
        if (raw) residual = r.signed(rawBits);
        else {
          const folded = r.unary()*scale + r.read(k);
          check(folded <= 0xfffffffe);
          residual = folded % 2 ? -(folded+1)/2 : folded/2;
        }
        let sum = 0;
        for (let j=0; j<order; j++) sum += coefficients[j] * out[i-j-1];
        out[i] = Math.floor(sum / divisor) + residual;
        check(Number.isSafeInteger(out[i]));
      }
    }
  }

  function channel(r, count, depth) {
    check(!r.read(1));
    const type = r.read(6), wasted = r.read(1) ? r.unary()+1 : 0;
    const bits = depth - wasted, out = new Float64Array(count);
    check(bits > 0);
    if (!type) out.fill(r.signed(bits));
    else if (type === 1) {
      for (let i=0; i<count; i++) out[i] = r.signed(bits);
    } else {
      const lpc = type >= 32, order = lpc ? type-31 : type-8;
      check((lpc || (order >= 0 && order <= 4)) && order <= count);
      for (let i=0; i<order; i++) out[i] = r.signed(bits);
      if (lpc) {
        const precision = r.read(4)+1, shift = r.signed(5);
        check(precision <= 15 && shift >= 0);
        predict(r, out, order, Array.from({length:order}, () => r.signed(precision)), shift);
      } else predict(r, out, order, fixed[order], 0);
    }
    const scale = 2 ** wasted, limit = 2 ** (bits-1);
    for (let i=0; i<count; i++) {
      check(out[i] >= -limit && out[i] < limit);
      out[i] *= scale;
    }
    return out;
  }

  function info(encoded, sample, frames) {
    const header = new DataView(encoded.buffer,encoded.byteOffset,encoded.byteLength);
    check(encoded.length >= 42 && header.getUint32(0) === 0x664c6143 &&
      (encoded[4]&127) === 0 && header.getUint32(4)%0x1000000 === 34, '잘못된 FLAC 헤더입니다');
    const packed = header.getUint32(18);
    const bits = ((packed >>> 4) & 31) + 1;
    check((packed >>> 12) === sample.rate && ((packed >>> 9)&7)+1 === sample.channels &&
      (sample.format === 'I16' ? bits === 16 : [16,24,32].includes(bits)), 'FLAC 샘플 형식이 일치하지 않습니다');
    const declared = (packed & 15) * 2**32 + header.getUint32(22);
    check(!declared || declared === frames, 'FLAC 샘플 길이가 일치하지 않습니다');
    return bits;
  }

  async function decode(encoded, sample, frames) {
    const bits = info(encoded, sample, frames), r = new Reader(encoded);
    const chunks = [], scale = 2 ** (bits-1), integer = sample.format === 'I16';
    r.pos = 4;
    let last;
    do {
      last = r.read(1);
      check(r.read(7) !== 127);
      const size = r.read(24);
      r.pos += size;
      check(r.pos <= encoded.length);
    } while (!last);
    let written = 0, frame = 0, nextYield = 262144;
    while (r.pos < encoded.length) {
      const start = r.pos;
      const {count, mode} = header(r, sample, bits, frame++, written);
      check(count <= frames-written, 'FLAC 샘플 길이 초과');
      const channels = Array.from({length:sample.channels}, (_,c) => {
        const side = mode === 9 ? c === 0 : mode >= 8 && c === 1;
        return channel(r, count, bits + Number(side));
      });
      if (r.used) check(!r.read(8-r.used));
      let crc = 0;
      for (let i=start; i<r.pos; i++) crc = ((crc<<8) ^ crc16[(crc>>>8)^encoded[i]]) & 65535;
      check(r.read(16) === crc, 'FLAC 프레임 CRC 오류');
      const pcm = new DataView(new ArrayBuffer(count * sample.channels * (integer ? 2 : 4)));
      for (let i=0, offset=0; i<count; i++) {
        const [a,b] = channels;
        if (mode === 8) b[i] = a[i]-b[i];
        if (mode === 9) a[i] += b[i];
        if (mode === 10) {
          const side = b[i];
          b[i] = a[i]-Math.floor(side/2);
          a[i] = b[i]+side;
        }
        for (const values of channels) {
          const value = values[i];
          check(value >= -scale && value < scale);
          if (integer) pcm.setInt16(offset,value,true);
          else pcm.setFloat32(offset,value/scale,true);
          offset += integer ? 2 : 4;
        }
      }
      chunks.push(pcm.buffer);
      written += count;
      if (written >= nextYield) {
        await new Promise(resolve => setTimeout(resolve,0));
        nextYield = written + 262144;
      }
    }
    check(written === frames, 'FLAC 샘플 길이 불일치');
    return new Blob(chunks);
  }
  return {info, decode};
})();
