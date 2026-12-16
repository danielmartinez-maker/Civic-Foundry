import type { DomainEvent, JournaledDomainEvent } from "./KernelTypes.ts";

export type DomainEventJournalSnapshot = Readonly<{
  events: readonly JournaledDomainEvent[];
  nextSequence: number;
}>;

/** Diagnostic history, never authoritative save state. Keep rollback copies bounded. */
const MAX_RETAINED_EVENTS = 4_096;

function validateTick(tick: number): void {
  if (!Number.isInteger(tick) || tick < 0)
    throw new Error("event tick must be a non-negative integer");
}

function validateIdentity(label: "type" | "source", value: string): void {
  if (value.trim().length === 0)
    throw new Error(`event ${label} must not be empty`);
}

function isolate(value: unknown): unknown {
  if (Array.isArray(value)) return Object.freeze(value.map(isolate));
  if (value && typeof value === "object") {
    const source = value as Record<string, unknown>;
    // Object.fromEntries preserves JSON keys such as "__proto__" as own data.
    return Object.freeze(
      Object.fromEntries(
        Object.keys(source).map((key) => [key, isolate(source[key])]),
      ),
    );
  }
  return value;
}

function cloneEvent(event: JournaledDomainEvent): JournaledDomainEvent {
  return Object.freeze({
    type: event.type,
    source: event.source,
    payload: isolate(event.payload),
    sequence: event.sequence,
    tick: event.tick,
  });
}

export class DomainEventJournal {
  private readonly events: JournaledDomainEvent[] = [];
  private head = 0;
  private nextSequence = 1;
  private readonly capacity: number;

  constructor(capacity = MAX_RETAINED_EVENTS) {
    if (
      !Number.isSafeInteger(capacity) ||
      capacity < 1 ||
      capacity > MAX_RETAINED_EVENTS
    ) {
      throw new Error(
        `event journal capacity must be between 1 and ${MAX_RETAINED_EVENTS}`,
      );
    }
    this.capacity = capacity;
  }

  append<TPayload>(
    tick: number,
    event: DomainEvent<TPayload>,
  ): JournaledDomainEvent {
    validateTick(tick);
    validateIdentity("type", event.type);
    validateIdentity("source", event.source);
    if (!Number.isSafeInteger(this.nextSequence + 1))
      throw new Error("event sequence exhausted");
    const journaled: JournaledDomainEvent = Object.freeze({
      type: event.type,
      source: event.source,
      payload: isolate(event.payload),
      sequence: this.nextSequence++,
      tick,
    });
    if (this.events.length < this.capacity) {
      this.events.push(journaled);
    } else {
      this.events[this.head] = journaled;
      this.head = (this.head + 1) % this.capacity;
    }
    return journaled;
  }

  list(): readonly JournaledDomainEvent[] {
    if (this.events.length < this.capacity || this.head === 0)
      return Object.freeze(this.events.slice());
    return Object.freeze([
      ...this.events.slice(this.head),
      ...this.events.slice(0, this.head),
    ]);
  }

  since(sequenceExclusive: number): readonly JournaledDomainEvent[] {
    if (!Number.isSafeInteger(sequenceExclusive) || sequenceExclusive < 0)
      throw new Error("event sequence must be a non-negative integer");
    return Object.freeze(
      this.list().filter((event) => event.sequence > sequenceExclusive),
    );
  }

  snapshot(): DomainEventJournalSnapshot {
    return Object.freeze({
      events: Object.freeze(this.list().map(cloneEvent)),
      nextSequence: this.nextSequence,
    });
  }

  restore(snapshot: DomainEventJournalSnapshot): void {
    if (
      !snapshot ||
      !Array.isArray(snapshot.events) ||
      !Number.isSafeInteger(snapshot.nextSequence) ||
      snapshot.nextSequence < 1
    ) {
      throw new Error("invalid event journal snapshot");
    }
    if (snapshot.events.length > this.capacity)
      throw new Error("event journal capacity exceeded by snapshot");
    const seen = new Set<number>();
    const restored = snapshot.events
      .map((event) => {
        validateTick(event.tick);
        validateIdentity("type", event.type);
        validateIdentity("source", event.source);
        if (
          !Number.isSafeInteger(event.sequence) ||
          event.sequence < 1 ||
          seen.has(event.sequence)
        )
          throw new Error("invalid event sequence");
        seen.add(event.sequence);
        return cloneEvent(event);
      })
      .sort((a, b) => a.sequence - b.sequence);
    if (restored.some((event) => event.sequence >= snapshot.nextSequence))
      throw new Error("event sequence exceeds next sequence");
    // Stage all validation and cloning before changing the live history.
    this.events.length = 0;
    this.events.push(...restored);
    this.head = 0;
    this.nextSequence = snapshot.nextSequence;
  }

  clearDiagnosticHistory(): void {
    this.events.length = 0;
    this.head = 0;
  }

  getNextSequence(): number {
    return this.nextSequence;
  }
}
