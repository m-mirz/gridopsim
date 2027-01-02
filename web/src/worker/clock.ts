/** Play time at a speed, spent on ticks that may each take a different time. */
export class Clock {
  speed = 0;
  private owed = 0;

  /** Lets `seconds` of play pass. */
  pass(seconds: number) {
    this.owed += seconds * this.speed;
  }

  /** Whether a tick of this length is due, which is then spent. */
  take(seconds: number): boolean {
    if (this.owed < seconds) return false;
    this.owed -= seconds;
    return true;
  }

  /** Drops what is left over. */
  forget() {
    this.owed = 0;
  }
}
