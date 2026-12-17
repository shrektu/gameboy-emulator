const STEREO_CHANNELS = 2;
const LEVEL_REPORT_INTERVAL_MS = 20;
const MS_PER_SEC = 1000;

class GbAudioProcessor extends AudioWorkletProcessor {
  private readonly buffer: Float32Array;
  private readonly capacityFrames: number;
  private readPos = 0;
  private writePos = 0;
  private queued = 0;
  private received = 0;
  private clearGen = 0;
  private framesSinceReport = 0;
  private readonly reportIntervalFrames: number;

  constructor() {
    super();
    this.capacityFrames = Math.max(1, Math.floor(sampleRate));
    this.buffer = new Float32Array(this.capacityFrames * STEREO_CHANNELS);
    this.reportIntervalFrames = Math.max(
      1,
      Math.floor((sampleRate * LEVEL_REPORT_INTERVAL_MS) / MS_PER_SEC),
    );
    this.port.onmessage = (event: MessageEvent<Float32Array | { type: "clear"; gen: number }>) => {
      if (!(event.data instanceof Float32Array)) {
        this.readPos = 0;
        this.writePos = 0;
        this.queued = 0;
        this.received = 0;
        this.clearGen = event.data.gen;
        return;
      }
      this.enqueue(event.data);
    };
  }

  private enqueue(interleaved: Float32Array): void {
    const incomingFrames = Math.floor(interleaved.length / STEREO_CHANNELS);
    const freeFrames = this.capacityFrames - this.queued;
    const toWrite = Math.min(incomingFrames, freeFrames);
    for (let i = 0; i < toWrite; i++) {
      const dst = this.writePos * STEREO_CHANNELS;
      const src = i * STEREO_CHANNELS;
      this.buffer[dst] = interleaved[src] ?? 0;
      this.buffer[dst + 1] = interleaved[src + 1] ?? 0;
      this.writePos = (this.writePos + 1) % this.capacityFrames;
    }
    this.queued += toWrite;
    this.received += toWrite;
  }

  process(_inputs: Float32Array[][], outputs: Float32Array[][]): boolean {
    const output = outputs[0];
    if (!output) {
      return true;
    }
    const left = output[0];
    const right = output[1];
    if (!left) {
      return true;
    }
    const frames = left.length;
    const available = Math.min(frames, this.queued);
    for (let i = 0; i < available; i++) {
      const src = this.readPos * STEREO_CHANNELS;
      left[i] = this.buffer[src] ?? 0;
      if (right) {
        right[i] = this.buffer[src + 1] ?? 0;
      }
      this.readPos = (this.readPos + 1) % this.capacityFrames;
    }
    for (let i = available; i < frames; i++) {
      left[i] = 0;
      if (right) {
        right[i] = 0;
      }
    }
    this.queued -= available;
    this.framesSinceReport += frames;
    if (this.framesSinceReport >= this.reportIntervalFrames) {
      this.framesSinceReport = 0;
      this.port.postMessage({
        queued: this.queued,
        received: this.received,
        gen: this.clearGen,
        frame: currentFrame + frames,
      });
    }
    return true;
  }
}

registerProcessor("gb-audio-processor", GbAudioProcessor);
