import workletUrl from "./audio-processor.ts?worker&url";

const PROCESSOR_NAME = "gb-audio-processor";
const STEREO_CHANNELS = 2;

interface WorkletReport {
  queued: number;
  received: number;
  gen: number;
  frame: number;
}

function audioClockFrame(ctx: AudioContext): number {
  return Math.round(ctx.currentTime * ctx.sampleRate);
}

export class WebAudioOutput {
  private ctx: AudioContext | null = null;
  private node: AudioWorkletNode | null = null;
  private reportedQueued = 0;
  private reportedReceived = 0;
  private reportedFrame = 0;
  private postedTotal = 0;
  private clearGen = 0;
  private active = false;
  private onStateChange: ((running: boolean) => void) | null = null;

  setStateChangeHandler(handler: (running: boolean) => void): void {
    this.onStateChange = handler;
  }

  async init(): Promise<number> {
    if (this.ctx) {
      return this.ctx.sampleRate;
    }
    const ctx = new AudioContext();
    this.ctx = ctx;
    ctx.onstatechange = () => {
      this.active = ctx.state === "running" && this.node !== null;
      this.onStateChange?.(this.active);
    };
    try {
      await ctx.audioWorklet.addModule(workletUrl);
      const node = new AudioWorkletNode(ctx, PROCESSOR_NAME, {
        numberOfInputs: 0,
        numberOfOutputs: 1,
        outputChannelCount: [STEREO_CHANNELS],
      });
      node.port.onmessage = (event: MessageEvent<WorkletReport>) => {
        if (event.data.gen !== this.clearGen) {
          return;
        }
        this.reportedQueued = event.data.queued;
        this.reportedReceived = event.data.received;
        this.reportedFrame = event.data.frame;
      };
      node.connect(ctx.destination);
      this.node = node;
      this.syncWorkletClear();
      this.active = ctx.state === "running";
    } catch {
      this.active = false;
      this.node = null;
      this.ctx = null;
      await ctx.close().catch(() => undefined);
    }
    return ctx.sampleRate;
  }

  async resume(): Promise<boolean> {
    if (!this.ctx || !this.node) {
      this.active = false;
      return false;
    }
    try {
      await this.ctx.resume();
      this.active = this.ctx.state === "running";
    } catch {
      this.active = false;
    }
    return this.active;
  }

  async suspend(): Promise<void> {
    if (!this.ctx) {
      return;
    }
    this.active = false;
    await this.ctx.suspend();
  }

  private syncWorkletClear(): void {
    this.reportedQueued = 0;
    this.reportedReceived = 0;
    this.reportedFrame = this.ctx ? audioClockFrame(this.ctx) : 0;
    this.postedTotal = 0;
    this.node?.port.postMessage({ type: "clear", gen: this.clearGen });
  }

  clear(): void {
    this.clearGen += 1;
    this.syncWorkletClear();
  }

  push(samples: Float32Array): void {
    if (!this.node || samples.length === 0) {
      return;
    }
    this.postedTotal += Math.floor(samples.length / STEREO_CHANNELS);
    this.node.port.postMessage(samples, [samples.buffer]);
  }

  queuedFrames(): number {
    if (!this.ctx || !this.active) {
      return this.reportedQueued;
    }
    const playedSinceReport = Math.max(0, audioClockFrame(this.ctx) - this.reportedFrame);
    const inFlight = Math.max(0, this.postedTotal - this.reportedReceived);
    return Math.max(0, this.reportedQueued + inFlight - playedSinceReport);
  }

  isRunning(): boolean {
    return this.active;
  }
}
