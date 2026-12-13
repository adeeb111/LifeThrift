export type Card = {
    item: string;
    domain: string;
    interval: number;
    ease: number;
    due: number;
    reviews: number;
    lapses: number;
    streak: number;
};
export type ReviewLog = {
    item: string;
    domain: string;
    at: number;
    elapsedDays: number;
    correct: boolean;
};
export declare function newCard(item: string, domain: string, now: number): Card;
/** Grades one answer. quality: 0 forgot, 1 hard, 2 good, 3 easy. Returns the next card and the review log entry. */
export declare function review(card: Card, quality: 0 | 1 | 2 | 3, now: number): {
    card: Card;
    log: ReviewLog;
};
export declare function due(cards: readonly Card[], now: number, limit?: number): Card[];
/** Share of answers kept after at least `minDays` since the last review, per domain. null when there is no such review yet. */
export declare function retention(logs: readonly ReviewLog[], minDays?: number): Record<string, {
    kept: number;
    asked: number;
    share: number | null;
}>;
/** L1 to L7 for one domain.
    L1 started, L2 a fifth mastered, L3 two fifths, L4 three fifths, L5 four fifths,
    L6 nine tenths mastered and at least 90% kept after a week, L7 everything mastered, 95% kept after a month and the
    held-out exam passed at 95% or more. Mastered means three right in a row. */
export declare function level(cards: readonly Card[], logs: readonly ReviewLog[], domain: string, exam?: {
    right: number;
    asked: number;
}): {
    level: number;
    mastered: number;
    total: number;
};
