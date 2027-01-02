// What passes between the page and the worker. The game's own types are those that
// crates/gridopsim-core serializes: snapshot.rs, command.rs, game.rs.

/** In km from the island's centre, x east and y north. */
export type Point = [number, number];
export type Pair = [number, number];

export interface GameDate {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute: number;
}

export interface Snapshot {
  /** Seconds since the start. */
  now: number;
  date: GameDate;
  /** Whether a line is overloaded, and the clock slow. */
  incident: boolean;
  gas: {
    stock_gwh: number;
    burn_mw: number;
    /** At the end of the year, before a delivery. */
    left_gwh: number;
    /** If that is before the end of the year. */
    empty_on: GameDate | null;
    full_gwh: number;
    deliveries_gwh: number[];
  };
  balance: { production: number; capacity: number; demand: number; served: number; losses: number };
  energy: { served_mwh: number; not_served_mwh: number; losses_mwh: number; gas_burnt_mwh: number };
  /** Million euros. */
  money: { balance: number; earned: number; spent: number; income_per_month: number };
  substations: Substation[];
  lines: Line[];
  events: GameEvent[];
  solves: number;
}

/** Something being built. */
export interface Works {
  ready_on: GameDate;
  /** The share that is built. */
  built: number;
  /** What is given back if it is given up now, million euros. */
  refund: number;
}

export interface Substation {
  id: number;
  name: string;
  at: Point;
  kv: number;
  own: boolean;
  /** Until it is ready. */
  works: Works | null;
  voltage: number | null;
  low_voltage: boolean;
  lines: number[];
  plants: Plant[];
  consumers: Consumer[];
}

export interface Plant {
  id: number;
  name: string;
  p_max: number;
  efficiency: number;
  p: number;
  q: number;
  runs: boolean;
}

export type Supply = 'waiting' | 'full' | 'part' | 'dark';

export interface Consumer {
  id: number;
  name: string;
  kind: 'town' | 'factory';
  demand: number;
  /** The most it wants this year. */
  peak: number;
  served: number;
  feeders: number;
  feeders_on: number;
  supply: Supply;
  cause: 'capacity' | 'undervoltage' | 'collapse' | null;
}

export interface Line {
  id: number;
  name: string;
  from: number;
  to: number;
  route: Point[];
  circuit: number;
  kv: number;
  conductor: string;
  length_km: number;
  rating_a: number;
  closed: [boolean, boolean];
  /** Until it is ready. */
  works: Works | null;
  /** The loading its protection opened it at, if it is open since. */
  tripped: number | null;
  /** The conductor's temperature rise as a share of the permissible one. */
  heat: number;
  /** If it is overloaded. */
  minutes_to_trip: number | null;
  flow: { p: Pair; q: Pair; amps: number; loading: number; losses: number } | null;
}

export interface GameEvent {
  id: number;
  at: number;
  tone: 'good' | 'info' | 'warning' | 'alarm';
  text: string;
}

export type Command =
  | { do: 'build_substation'; at: Point }
  | { do: 'build_line'; from: number; to: number; bends: Point[] }
  | { do: 'remove_line'; id: number }
  | { do: 'remove_substation'; id: number }
  | { do: 'switch_line'; id: number; closed: boolean }
  | { do: 'set_breaker'; substation: number; bay: number; closed: boolean };

export interface Quote {
  length_km: number | null;
  /** Million euros, and days as they are played. */
  cost_meur: number | null;
  days: number | null;
  refusal: string | null;
}

/** Each request with what answers it. */
export interface Calls {
  /** A new game; the answer is the coast. */
  start: { ask: { seed: number }; answer: Point[] };
  /** Why it was refused, if it was. */
  apply: { ask: { command: Command }; answer: string | null };
  quote: { ask: { command: Command }; answer: Quote };
  /** Of a line on its way over `over`. */
  quoteRoute: { ask: { from: number; over: Point[] }; answer: Quote };
  /** Times normal speed; 0 is paused. */
  speed: { ask: { speed: number }; answer: null };
}

export type Kind = keyof Calls;
export type Request = { [K in Kind]: { id: number; kind: K } & Calls[K]['ask'] }[Kind];

export type Message =
  | { kind: 'answer'; id: number; answer: unknown }
  | { kind: 'error'; id: number; error: string }
  /** After every change, and every tick or few. `ms` is how long a tick took. */
  | { kind: 'snapshot'; snapshot: Snapshot; ms: number }
  /** The game is lost to a mistake in the program. */
  | { kind: 'stopped'; error: string };
