/** Most ticks at once: after a pause of the browser's, time is lost rather than caught up. */
const MOST = 8;

/** How many ticks are due, at a speed. */
export class Clock {
  speed = 0;
  private owed = 0;

  constructor(private readonly secondsPerTick: number) {}

  /** Lets `seconds` of play pass. */
  pass(seconds: number): number {
    this.owed += (seconds * this.speed) / this.secondsPerTick;
    const due = Math.floor(this.owed);
    this.owed = due > MOST ? 0 : this.owed - due;
    return Math.min(due, MOST);
  }
}
