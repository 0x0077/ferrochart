// Types of the line triggers of @ferrochart/core.
import type { FerroChart } from './ferrochart_wasm.js';

/**
 * Logical index of `time` by the chart's rules for drawings: exact on bars,
 * interpolated between them, extrapolated beyond the data with the spacing of
 * the two bars at that end. `null` without data.
 */
export declare function logicalIndexOf(chart: FerroChart, time: number | bigint | Date): number | null;

export interface LineTriggerEvent {
  /** Id of the drawing. */
  drawing: number;
  mode: LineTriggerOptions['mode'] & string;
  /** UTC ms passed to `update`. */
  time: number;
  price: number;
  /** Price of the line at `time`. */
  line: number;
}

export interface LineTriggerOptions {
  /**
   * `'touch'` (default): the price reaches or crosses the line. `'crossUp'`:
   * from below to on or above it. `'crossDown'`: from above to on or below.
   * `'close'`: a closed bar (`update(time, price, true)`) closes on the other
   * side than the last one.
   */
  mode?: 'touch' | 'crossUp' | 'crossDown' | 'close';
  /** Default `true`: the trigger stops after firing. */
  once?: boolean;
  /** Called synchronously by `update`; what it throws goes to the caller of `update`. */
  onTrigger(event: LineTriggerEvent): void;
}

export interface LineTrigger {
  /** `false` after it fired (with `once`), after the drawing was removed, or after `destroy()`. */
  readonly active: boolean;
  /** Price of the line at `time`; `null` outside the segment or ray, or when inactive. */
  lineAt(time: number | bigint | Date): number | null;
  /**
   * Feeds a price at `time` (usually the opening time of its bar); returns
   * whether it fired. The first update, the first one after the price was
   * outside the segment, and the first one after the drawing was modified
   * only take a base. Prices that are not finite numbers are ignored.
   */
  update(time: number | bigint | Date, price: number, closed?: boolean): boolean;
  /** Removes the listeners; call it before `chart.destroy()`. */
  destroy(): void;
}

/**
 * Watches a `trend_line`, `ray`, `extended_line`, `horizontal_line` or
 * `horizontal_ray` drawing. On a logarithmic scale the line is straight in
 * log price, as drawn. Throws a `TypeError` for other kinds or an unknown id.
 */
export declare function createLineTrigger(chart: FerroChart, drawing: number, options: LineTriggerOptions): LineTrigger;
