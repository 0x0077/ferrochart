// Types of the chart trading tools of @ferrochart/core.
import type { Color, FerroChart, Marker, Series } from './ferrochart_wasm.js';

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
  /** `'liquidation'`: a solid orange line, e.g. at {@link liquidationPrice}. */
  kind: 'order' | 'position' | 'takeProfit' | 'stopLoss' | 'liquidation';
  price: number;
  quantity?: number;
  /** Text at the right end; by default the kind and quantity. */
  title?: string;
  color?: Color;
  /** Default `true`, `false` for positions and liquidations. */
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

/** An order the user wants, without a target or stop. Nothing was sent anywhere. */
export interface SimpleOrderIntent {
  side: 'buy' | 'sell';
  type: 'market' | 'limit' | 'stop';
  /** Not for `'market'`. */
  price?: number;
  quantity: number;
}

export interface LadderOptions {
  side: 'buy' | 'sell';
  /** Price of the first order, the one nearest the market. */
  from: number;
  /** Price of the last order, the farthest. */
  to: number;
  /** Number of orders, 1–1000. */
  count: number;
  /** Quantity shared by the orders; their sum never exceeds it. */
  total: number;
  /** Weights from the first order to the last: `'flat'` (default) equal, `'linear'` 1…n, `'geometric'` `ratio^k`. */
  distribution?: 'flat' | 'linear' | 'geometric';
  /** Of `'geometric'`; default 1.5. */
  ratio?: number;
  /** Prices are rounded to a multiple of this. */
  priceStep?: number;
  /** Quantities are rounded down to a multiple of this; the remainder goes to the last order. Without it they are not rounded. */
  quantityStep?: number;
}

/**
 * Limit orders evenly spaced from `from` to `to`. Orders that round to the
 * same price are merged and empty ones dropped, so there may be fewer than
 * `count`. For a grid, call it once for each side. Throws a `TypeError` for
 * invalid options.
 */
export declare function ladderOrders(options: LadderOptions): (SimpleOrderIntent & { type: 'limit'; price: number })[];

export type TrailingStopOptions = {
  /** `'buy'` for a long position (the stop trails below), `'sell'` for a short. */
  side: 'buy' | 'sell';
  /** Price at which the stop starts to trail; before it, `update` does nothing. */
  activation?: number;
  /** Initial stop. */
  stop?: number;
  /** Stops are rounded away from the market to a multiple of this. */
  priceStep?: number;
} & ({ /** Price distance from the market. */ distance: number; percent?: undefined }
  | { /** Distance in percent of the price (1 = 1%), less than 100. */ percent: number; distance?: undefined });

export interface TrailingStop {
  /** The current stop, `null` before the first. */
  readonly stop: number | null;
  /** Whether `activation` was reached (always `true` without it). */
  readonly active: boolean;
  /**
   * Feeds a price; returns the new stop if it moved, else `null`. The stop only
   * moves in the position's favour. Prices that are not positive and finite are
   * ignored.
   */
  update(price: number): number | null;
}

/** A trailing stop. Showing it and modifying the order are the page's own. */
export declare function trailingStop(options: TrailingStopOptions): TrailingStop;

/**
 * Estimated liquidation price of a linear contract with isolated margin, one
 * maintenance margin rate and no fees: for a long,
 * `(entry - margin / quantity) / (1 - maintenanceRate)`; for a short,
 * `(entry + margin / quantity) / (1 + maintenanceRate)`. `null` when it is not
 * positive. Exchanges differ (fees, tiers, cross margin): prefer the price your
 * exchange gives.
 */
export declare function liquidationPrice(o: {
  side: 'buy' | 'sell';
  entry: number;
  quantity: number;
  /** Margin of the position, in the quote currency. */
  margin: number;
  /** 0 ≤ rate < 1, e.g. 0.005. */
  maintenanceRate: number;
}): number | null;

/** An execution reported by your exchange. */
export interface Fill {
  /** Your own id; an integer id of the first fill of a marker becomes the marker's `id`. */
  id?: string | number;
  /** UTC ms or a `Date`. */
  time: number | bigint | Date;
  price: number;
  quantity: number;
  side: 'buy' | 'sell';
}

export interface TradeMarkerInfo {
  side: 'buy' | 'sell';
  /** Average price, weighted by quantity. */
  price: number;
  quantity: number;
  fills: Fill[];
}

export interface TradeMarkersOptions {
  /**
   * Opening times of the bars, ascending (e.g. `data.time`). Fills are moved to
   * the bar they happened in and merged per bar and side; fills before the
   * first bar are dropped. Without it, only fills at the same time are merged
   * (markers snap to the next bar).
   */
  times?: ArrayLike<number | bigint | Date>;
  /** Default `'#26a69a'`. */
  buyColor?: Color;
  /** Default `'#ef5350'`. */
  sellColor?: Color;
  /** Diameter in CSS px, 4–64. */
  size?: number;
  /** Text of a marker; default `'B 2'` / `'S 2'`; `false` for none. */
  text?: ((m: TradeMarkerInfo) => string) | false;
}

/**
 * Fills as `atPrice` markers (arrow up for buys, down for sells), sorted by
 * time. Merge them with your own markers and pass them to `setMarkers`; each
 * has its fills in `fills`, handed back in `click` and `markerHover`.
 */
export declare function tradeMarkers(fills: Fill[], options?: TradeMarkersOptions): (Marker & { position: 'atPrice'; price: number; fills: Fill[] })[];

export interface OrderButtonOptions {
  /** The chart's canvas; the button and menu are placed after it, so its parent should be positioned. */
  canvas: HTMLCanvasElement;
  /** The last traded price; decides limit or stop. Nothing is offered while it is not positive. */
  lastPrice(): number | null | undefined;
  /** Sends the order. The menu waits for it; a rejection's message is shown in the menu. */
  onOrder(intent: SimpleOrderIntent & { type: 'limit' | 'stop'; price: number }): void | Promise<void>;
  /** Quantity of the orders, or a function giving it (e.g. from your own field); items are disabled while it is not positive. */
  quantity: number | (() => number | null | undefined);
  /** Prices are rounded to a multiple of this (and shown with its decimals). */
  priceStep?: number;
  /** Text of a price in the menu. */
  formatPrice?(price: number): string;
  /** Texts (translations). `add` is the accessible name of the "+". */
  text?: Partial<Record<'buyLimit' | 'sellLimit' | 'buyStop' | 'sellStop' | 'add' | 'failed', string>>;
}

export interface OrderButton {
  /** The "+" button. */
  readonly plus: HTMLButtonElement;
  /** The menu (`role="menu"`). */
  readonly menu: HTMLElement;
  /** Opens the menu at a price, e.g. from your own control; `false` when there is nothing to offer. */
  open(price: number): boolean;
  close(): void;
  /** Removes the elements, the layer and the listeners; call it before `chart.destroy()`. */
  destroy(): void;
}

/**
 * A "+" at the crosshair's height beside the price axis of the main pane, and
 * a right click on empty plot (not on a drawing, a price line or an axis),
 * open a menu with the two orders that make sense at that price: below the
 * last price a buy limit and a sell stop, above it a sell limit and a buy
 * stop. Arrow keys move in the menu, Enter chooses, Escape, a click outside or
 * panning closes it.
 */
export declare function createOrderButton(chart: FerroChart, series: Series, options: OrderButtonOptions): OrderButton;

export interface QuickTradeOptions {
  /** The chart's canvas; the panel is placed after it, so its parent should be positioned. */
  canvas: HTMLCanvasElement;
  /** Sends a market order. The buttons wait for it; a rejection's message is shown. */
  onOrder(intent: SimpleOrderIntent & { type: 'market' }): void | Promise<void>;
  /** Initial quantity; the user can change it in the panel. */
  quantity?: number;
  /** Typed quantities are rounded down to a multiple of this. */
  quantityStep?: number;
  /** Default `true`: the first click arms the button (it reads Confirm), a second one within 3 s sends; Escape cancels. */
  confirm?: boolean;
  /** Prices are shown with the decimals of this step (by default with 6 significant digits). */
  priceStep?: number;
  /** Text of the bid, ask and spread; overrides `priceStep`. */
  formatPrice?(price: number): string;
  /** Texts (translations). */
  text?: Partial<Record<'buy' | 'sell' | 'confirm' | 'quantity' | 'spread' | 'failed', string>>;
}

export interface QuickTrade {
  readonly element: HTMLElement;
  /** Best bid and ask from your feed; `null` (or prices that are not positive) disables the buttons. */
  setQuote(quote: { bid: number; ask: number } | null): void;
  /** The quantity; setting it rounds down to `quantityStep`. */
  quantity: number | null;
  /** Removes the panel, the layer and the listeners; call it before `chart.destroy()`. */
  destroy(): void;
}

/**
 * Sell (at the bid) and buy (at the ask) buttons at market over the top left
 * of the plot, with the spread and the quantity between them. They are
 * disabled without a quote or a quantity.
 */
export declare function createQuickTrade(chart: FerroChart, options: QuickTradeOptions): QuickTrade;
