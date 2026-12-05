// Web Audio procedural FM synthesizer matching NOEMA's 12 harmonic scales and 6 timbre families.
(function (globalScope) {
  "use strict";

  const SCALES = [
    [1.0, 9 / 8, 5 / 4, 45 / 32, 3 / 2, 5 / 3, 15 / 8, 2.0],
    [1.0, 9 / 8, 6 / 5, 3 / 2, 8 / 5, 2.0, 9 / 4, 12 / 5],
    [1.0, 16 / 15, 5 / 4, 4 / 3, 3 / 2, 8 / 5, 9 / 5, 2.0],
    [1.0, 9 / 8, 5 / 4, 45 / 32, 8 / 5, 9 / 5, 2.0, 9 / 4],
    [1.0, 27 / 25, 9 / 7, 7 / 5, 5 / 3, 9 / 5, 15 / 7, 3.0],
    [1.0, 5 / 4, 3 / 2, 7 / 4, 2.0, 9 / 4, 5 / 2, 11 / 4],
    [1.0, 6 / 5, 4 / 3, 3 / 2, 9 / 5, 2.0, 12 / 5, 8 / 3],
    [1.0, 16 / 15, 6 / 5, 45 / 32, 3 / 2, 8 / 5, 9 / 5, 2.0],
    [1.0, 8 / 7, 4 / 3, 14 / 9, 16 / 9, 2.0, 16 / 7, 8 / 3],
    [1.0, 9 / 8, 4 / 3, 3 / 2, 27 / 16, 2.0, 9 / 4, 8 / 3],
    [1.0, 11 / 10, 5 / 4, 11 / 8, 3 / 2, 13 / 8, 15 / 8, 2.0],
    [1.0, 7 / 6, 4 / 3, 3 / 2, 7 / 4, 2.0, 7 / 3, 3.0],
  ];

  class WebSynthEngine {
    constructor() {
      this.ctx = null;
      this.masterGain = null;
      this.muted = false;
      this.volume = 0.45;
      this.activeVoices = 0;
      this.maxVoices = 14;
    }

    ensureStarted() {
      if (this.muted) return false;
      const AudioCtx = globalScope.AudioContext || globalScope.webkitAudioContext;
      if (!AudioCtx) return false;
      if (!this.ctx) {
        this.ctx = new AudioCtx();
        this.masterGain = this.ctx.createGain();
        this.masterGain.gain.value = this.volume * 0.28;
        this.masterGain.connect(this.ctx.destination);
      }
      if (this.ctx.state === "suspended") {
        this.ctx.resume().catch(() => {});
      }
      return this.ctx.state === "running";
    }

    setVolume(vol) {
      this.volume = Math.max(0, Math.min(1, Number(vol) || 0));
      if (this.masterGain && this.ctx) {
        this.masterGain.gain.setTargetAtTime(
          this.muted ? 0 : this.volume * 0.28,
          this.ctx.currentTime,
          0.03
        );
      }
    }

    setMuted(muted) {
      this.muted = Boolean(muted);
      this.setVolume(this.volume);
    }

    playNote(sonic, pitchIdx, kind, panVal, intensity) {
      if (this.muted || this.volume <= 0.005 || this.activeVoices >= this.maxVoices) return;
      if (!this.ensureStarted()) return;

      const scale = SCALES[(sonic.scale_id || 0) % SCALES.length];
      const ratio = scale[pitchIdx % scale.length];
      const octave = 1 << (Math.floor(pitchIdx / scale.length) % 2);
      const baseFreq = Math.max(48, Math.min(2400, (sonic.root_freq || 110) * ratio * octave));

      const timbre = sonic.timbre || "GlassBell";
      const timbreDecay =
        timbre === "ChitinPercussion" ? 0.16 : timbre === "HarmonicPad" ? 0.55 : 0.34;
      const dur = kind === "footstep" ? 0.07 : kind === "chime" ? 0.55 : timbreDecay;

      const now = this.ctx.currentTime;
      const carrier = this.ctx.createOscillator();
      const mod = this.ctx.createOscillator();
      const modGain = this.ctx.createGain();
      const env = this.ctx.createGain();
      const panner = this.ctx.createStereoPanner ? this.ctx.createStereoPanner() : null;

      const freq = kind === "footstep" ? baseFreq * 0.65 : baseFreq;
      carrier.type = "sine";
      carrier.frequency.setValueAtTime(freq, now);
      mod.type = "sine";
      mod.frequency.setValueAtTime(freq * (sonic.fm_ratio || 1.5), now);

      const amp = Math.max(0.02, Math.min(0.25, (intensity || 0.7) * 0.16));
      modGain.gain.setValueAtTime(freq * (sonic.fm_brightness || 1.0) * 0.85, now);
      modGain.gain.exponentialRampToValueAtTime(1.0, now + dur);

      env.gain.setValueAtTime(0.0001, now);
      env.gain.linearRampToValueAtTime(amp, now + 0.006);
      env.gain.exponentialRampToValueAtTime(0.0001, now + dur);

      mod.connect(modGain);
      modGain.connect(carrier.frequency);
      carrier.connect(env);

      if (panner) {
        panner.pan.setValueAtTime(Math.max(-0.9, Math.min(0.9, panVal || 0)), now);
        env.connect(panner);
        panner.connect(this.masterGain);
      } else {
        env.connect(this.masterGain);
      }

      this.activeVoices += 1;
      carrier.onended = () => {
        this.activeVoices = Math.max(0, this.activeVoices - 1);
      };
      carrier.start(now);
      mod.start(now);
      carrier.stop(now + dur + 0.02);
      mod.stop(now + dur + 0.02);
    }

    dispose() {
      if (this.ctx) {
        this.ctx.close().catch(() => {});
        this.ctx = null;
        this.masterGain = null;
      }
      this.activeVoices = 0;
    }
  }

  globalScope.NoemaAudio = {
    WebSynthEngine,
  };
})(typeof globalThis !== "undefined" ? globalThis : window);
