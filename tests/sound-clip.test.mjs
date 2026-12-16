import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  MAX_INPUT_FILE_BYTES,
  MAX_SOUND_SECONDS,
  SOUND_SAMPLE_RATE,
  clipToMax,
  downmix,
  durationError,
  encodeWav,
  fileSizeError,
  formatSeconds,
  microphoneErrorMessage,
  recordingSecondsLeft,
} from "../src/lib/soundClip.ts";

const ascii = (bytes, at, len) => String.fromCharCode(...bytes.subarray(at, at + len));

describe("codifica WAV dei suoni personalizzati", () => {
  it("scrive un'intestazione RIFF/WAVE PCM 16 bit mono coerente", () => {
    const wav = encodeWav(new Float32Array(10), SOUND_SAMPLE_RATE);
    const view = new DataView(wav.buffer);
    assert.equal(wav.length, 44 + 20);
    assert.equal(ascii(wav, 0, 4), "RIFF");
    assert.equal(view.getUint32(4, true), wav.length - 8);
    assert.equal(ascii(wav, 8, 4), "WAVE");
    assert.equal(ascii(wav, 12, 4), "fmt ");
    assert.equal(view.getUint32(16, true), 16);
    assert.equal(view.getUint16(20, true), 1, "PCM");
    assert.equal(view.getUint16(22, true), 1, "mono");
    assert.equal(view.getUint32(24, true), SOUND_SAMPLE_RATE);
    assert.equal(view.getUint32(28, true), SOUND_SAMPLE_RATE * 2, "byte rate");
    assert.equal(view.getUint16(32, true), 2, "block align");
    assert.equal(view.getUint16(34, true), 16);
    assert.equal(ascii(wav, 36, 4), "data");
    assert.equal(view.getUint32(40, true), 20);
  });

  it("converte i campioni in interi a 16 bit e satura oltre [-1, 1]", () => {
    const wav = encodeWav(new Float32Array([0, 1, -1, 0.5, 2, -3]), 8000);
    const view = new DataView(wav.buffer);
    const samples = [0, 1, 2, 3, 4, 5].map((i) => view.getInt16(44 + i * 2, true));
    assert.deepEqual(samples, [0, 32767, -32767, 16384, 32767, -32767]);
  });

  it("un suono vuoto ha solo l'intestazione", () => {
    assert.equal(encodeWav(new Float32Array(0), 8000).length, 44);
  });
});

describe("canali, durata e limiti", () => {
  it("downmix fa la media dei canali sulla lunghezza più corta", () => {
    assert.deepEqual([...downmix([new Float32Array([0.5, 1, 1]), new Float32Array([-0.5, 0])])], [0, 0.5]);
    const mono = new Float32Array([0.25]);
    assert.equal(downmix([mono]), mono);
    assert.equal(downmix([]).length, 0);
  });

  it("rifiuta i file oltre 8 secondi (con una piccola tolleranza) e quelli vuoti", () => {
    assert.equal(durationError(5), null);
    assert.equal(durationError(MAX_SOUND_SECONDS), null);
    assert.equal(durationError(MAX_SOUND_SECONDS + 0.04), null);
    assert.match(durationError(10), /dura 10,0 s: al massimo 8 secondi/);
    assert.match(durationError(0), /vuoto/);
    assert.match(durationError(Number.NaN), /vuoto/);
  });

  it("taglia una registrazione a 8 secondi senza copiare quelle più corte", () => {
    const rate = 100;
    const long = new Float32Array(rate * MAX_SOUND_SECONDS + 7);
    assert.equal(clipToMax(long, rate).length, rate * MAX_SOUND_SECONDS);
    const short = new Float32Array(rate);
    assert.equal(clipToMax(short, rate), short);
  });

  it("rifiuta i file troppo grandi prima di decodificarli", () => {
    assert.equal(fileSizeError(MAX_INPUT_FILE_BYTES), null);
    assert.match(fileSizeError(MAX_INPUT_FILE_BYTES + 1), /troppo grande: al massimo 20 MB/);
  });

  it("formatta la durata con un decimale", () => {
    assert.equal(formatSeconds(3.24), "3,2 s");
    assert.equal(formatSeconds(8), "8,0 s");
  });

  it("conta alla rovescia i secondi della registrazione fino a zero", () => {
    assert.equal(recordingSecondsLeft(1000, 1000), 8);
    assert.equal(recordingSecondsLeft(1000, 1100), 8);
    assert.equal(recordingSecondsLeft(1000, 2000), 7);
    assert.equal(recordingSecondsLeft(1000, 8900), 1);
    assert.equal(recordingSecondsLeft(1000, 20_000), 0);
    assert.equal(recordingSecondsLeft(1000, 0), 8, "orologio all'indietro");
  });

  it("spiega perché il microfono non si può usare", () => {
    assert.match(microphoneErrorMessage("NotAllowedError"), /negato/);
    assert.match(microphoneErrorMessage("NotFoundError"), /Nessun microfono/);
    assert.match(microphoneErrorMessage("NotReadableError"), /in uso/);
    assert.match(microphoneErrorMessage("Unsupported"), /non è disponibile in questa finestra/);
    assert.match(microphoneErrorMessage(undefined), /non è disponibile/);
  });
});
