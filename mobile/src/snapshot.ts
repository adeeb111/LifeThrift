// What the PC app hands the phone: a small, read-only summary, encrypted in the
// person's own Drive folder. The phone never holds the full history.
export type Money = { minor: number; currency: string };

export interface Snapshot {
  version: 1;
  made_at: string; // when the PC last refreshed it
  today: {
    status: "on_track" | "tight" | "over";
    left_at_end: Money; // projected, at this pace
    safe_per_day: Money;
    bills_left: Money;
    buffer_days: number;
    saving_pct: number;
    spent: Money;
    plan: Money; // money in, projected
    day: number;
    days_in_month: number;
    empty?: boolean; // nothing imported this month yet
    low_data?: boolean; // under 2 months of statements: rough
  };
  needs: { icon: string; text: string; detail?: string; warn?: boolean }[];
  why: {
    this_label: string; base_label: string; this_total: Money; base_total: Money;
    reasons: { key: string; delta: Money; shops: { name: string; delta: Money; visits: string }[] }[];
  };
  spending: { label: string; total: Money; categories: { name: string; spent: Money; shops: { name: string; spent: Money }[] }[] };
  recent: { date: string; name: string; amount: Money; category?: string | null }[];
  received?: string[]; // receipt files from this phone the PC has read
  unreadable?: string[]; // receipt files the PC couldn't open (sealed with an older passphrase)
}

/** Made-up data so the screens can be designed before the PC writes real snapshots. */
export const demo: Snapshot = {
  version: 1,
  made_at: "2026-12-02T20:15:00",
  today: {
    status: "on_track", left_at_end: { minor: 215800, currency: "CAD" }, safe_per_day: { minor: 10500, currency: "CAD" },
    bills_left: { minor: 12800, currency: "CAD" }, buffer_days: 23, saving_pct: 37,
    spent: { minor: 31865, currency: "CAD" }, plan: { minor: 580000, currency: "CAD" }, day: 2, days_in_month: 31,
  },
  needs: [
    { icon: "calendar", text: "Rent", detail: "in 2 days", warn: true },
    { icon: "copy", text: "Sample Shop", detail: "charged twice · $42.99" },
    { icon: "landmark", text: "2 bank fees", detail: "$19.95" },
    { icon: "arrow-up-right", text: "Phone Co", detail: "price went up · $9.04" },
  ],
  why: {
    this_label: "November", base_label: "October", this_total: { minor: 318650, currency: "CAD" }, base_total: { minor: 280000, currency: "CAD" },
    reasons: [
      { key: "one_time", delta: { minor: 18000, currency: "CAD" }, shops: [{ name: "Auto Repair Shop", delta: { minor: 18000, currency: "CAD" }, visits: "1 visit" }] },
      { key: "paid_more", delta: { minor: 8450, currency: "CAD" }, shops: [{ name: "Fresh Market", delta: { minor: 5200, currency: "CAD" }, visits: "$100 → $113 each" }, { name: "Sample Cafe", delta: { minor: 3250, currency: "CAD" }, visits: "$6 → $12.50 each" }] },
      { key: "more_often", delta: { minor: 7200, currency: "CAD" }, shops: [{ name: "Pizza Place", delta: { minor: 4800, currency: "CAD" }, visits: "1 → 3 visits" }, { name: "Sample Cafe", delta: { minor: 2400, currency: "CAD" }, visits: "3 → 5 visits" }] },
      { key: "bills", delta: { minor: 5000, currency: "CAD" }, shops: [{ name: "Phone Co", delta: { minor: 4800, currency: "CAD" }, visits: "$50 → $98" }, { name: "Streamflix", delta: { minor: 200, currency: "CAD" }, visits: "$15.99 → $17.99" }] },
      { key: "new_places", delta: { minor: 3000, currency: "CAD" }, shops: [{ name: "New Bakery", delta: { minor: 3000, currency: "CAD" }, visits: "2 visits" }] },
      { key: "stopped", delta: { minor: -3000, currency: "CAD" }, shops: [{ name: "Old Gym", delta: { minor: -3000, currency: "CAD" }, visits: "none now" }] },
    ],
  },
  spending: {
    label: "December so far", total: { minor: 31865, currency: "CAD" },
    categories: [
      { name: "Groceries", spent: { minor: 14230, currency: "CAD" }, shops: [{ name: "Fresh Market", spent: { minor: 11230, currency: "CAD" } }, { name: "Corner Store", spent: { minor: 3000, currency: "CAD" } }] },
      { name: "Eating out", spent: { minor: 8635, currency: "CAD" }, shops: [{ name: "Sample Cafe", spent: { minor: 2635, currency: "CAD" } }, { name: "Pizza Place", spent: { minor: 6000, currency: "CAD" } }] },
      { name: "Transport", spent: { minor: 5500, currency: "CAD" }, shops: [{ name: "Gas Station", spent: { minor: 5500, currency: "CAD" } }] },
      { name: "Subscriptions", spent: { minor: 3500, currency: "CAD" }, shops: [{ name: "Streamflix", spent: { minor: 1799, currency: "CAD" } }, { name: "Music App", spent: { minor: 1701, currency: "CAD" } }] },
    ],
  },
  recent: [
    { date: "2026-12-02", name: "Fresh Market", amount: { minor: -6412, currency: "CAD" }, category: "Groceries" },
    { date: "2026-12-02", name: "Sample Cafe", amount: { minor: -575, currency: "CAD" }, category: "Eating out" },
    { date: "2026-12-01", name: "Rent", amount: { minor: -185000, currency: "CAD" }, category: "Housing" },
    { date: "2026-12-01", name: "Payroll", amount: { minor: 290000, currency: "CAD" }, category: "Income" },
  ],
  received: [],
};
