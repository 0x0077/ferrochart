// Types of the chart trading tools of @ferrochart/core.
import type { Color, FerroChart, Series } from './ferrochart_wasm.js';

/**
 * Units to trade so that going from `entry` to `stop` loses `risk`
 * (`risk / |entry - stop|`), rounded down to a multiple of `step`; 0 when
 * there is none (no distance, no risk, or less than one step).
 */
export declare function riskQuantity(o: { entry: number; stop: number; risk: number; step?: number }): number;

/** What the user asked for with Place order. Nothing was sent anywhere. */
export interface OrderIntent {
  side: 'buy' | 'sell';
  entry: number;
  target: number;
  stop: number;
  quantity: number;
  /** Id of the position drawing. */
  drawing: number;
}

export interface TradeTicketOptions {
  /** The chart's canvas; the card is placed after it, so its parent should be positioned. */
  canvas: HTMLCanvasElement;
  /** Sends the order. The button waits for it; a rejection's message is shown. */
  onPlaceOrder(intent: OrderIntent): void | Promise<void>;
  /** Amount to lose at the stop; sizes positions that have no quantity. */
  risk?: number;
  /** Sign written before amounts on the drawing, e.g. `'$'` (at most 8 bytes). */
  currency?: string;
  /** Prices of intents are rounded to a multiple of this. */
  priceStep?: number;
  /** Quantities are multiples of this. */
  quantityStep?: number;
  /** Texts of the card (translations). */
  text?: Partial<Record<'long' | 'short' | 'quantity' | 'risk' | 'placeOrder' | 'placing' | 'failed', string>>;
}

export interface TradeTicket {
  readonly element: HTMLElement;
  /** Removes the card and its listeners; call it before `chart.destroy()`. */
  destroy(): void;
}

/**
 * Shows a card beside the selected `long_position` or `short_position`
 * drawing: side, quantity, risk and a Place order button. On a canvas
 * narrower than 480 CSS px it is docked under the canvas if the parent has
 * room there, else over the canvas' bottom.
 */
export declare function createTradeTicket(chart: FerroChart, series: Series, options: TradeTicketOptions): TradeTicket;

export interface TradingLine {
  /** Your own id. */
  id: string | number;
  kind: 'order' | 'position' | 'takeProfit' | 'stopLoss';
  price: number;
  quantity?: number;
  /** Text at the right end; by default the kind and quantity. */
  title?: string;
  color?: Color;
  /** Default `true`, `false` for positions. */
  draggable?: boolean;
}

export interface TradingLinesOptions {
  /**
   * The user dropped a line at `price`. The line cannot be dragged until this
   * settles; a rejection or `false` puts it back to `from`. Without it lines
   * cannot be dragged.
   */
  onModify?(change: { id: string | number; kind: TradingLine['kind']; from: number; price: number }): unknown;
  /** A rejection of `onModify`. */
  onError?(error: unknown, id: string | number): void;
  /** Dragged prices are rounded to a multiple of this. */
  priceStep?: number | null;
}

export interface TradingLines {
  /** Adds a line, or replaces the one with the same id. */
  set(line: TradingLine): void;
  get(id: string | number): TradingLine | undefined;
  ids(): (string | number)[];
  /** Whether there was one. */
  remove(id: string | number): boolean;
  /** Removes all lines and listeners; call it before `chart.destroy()`. */
  destroy(): void;
}

export declare function createTradingLines(chart: FerroChart, series: Series, options?: TradingLinesOptions): TradingLines;
