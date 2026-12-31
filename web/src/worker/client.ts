import type { Calls, Kind, Message, Snapshot } from './protocol';

/** The part of a Worker this uses, so that tests can stand in for one. */
export interface WorkerLike {
  onmessage: ((event: MessageEvent<Message>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
  postMessage(message: unknown): void;
}

type Pending = { resolve: (answer: never) => void; reject: (error: Error) => void };

export interface Told {
  snapshot: (snapshot: Snapshot, ms: number) => void;
  /** The game cannot go on. */
  stopped: (error: string) => void;
}

/** The game in the worker: requests as promises, and its snapshots as they come. */
export class Client {
  private pending = new Map<number, Pending>();
  private next = 0;

  constructor(
    private readonly worker: WorkerLike,
    told: Told,
  ) {
    worker.onmessage = ({ data }) => {
      if (data.kind === 'snapshot') return told.snapshot(data.snapshot, data.ms);
      if (data.kind === 'stopped') return told.stopped(data.error);
      const pending = this.pending.get(data.id);
      this.pending.delete(data.id);
      if (data.kind === 'answer') pending?.resolve(data.answer as never);
      else pending?.reject(new Error(data.error));
    };
    worker.onerror = (event) => told.stopped(event.message || 'The worker stopped');
  }

  ask<K extends Kind>(kind: K, ask: Calls[K]['ask']): Promise<Calls[K]['answer']> {
    const id = this.next++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.worker.postMessage({ id, kind, ...ask });
    });
  }
}
