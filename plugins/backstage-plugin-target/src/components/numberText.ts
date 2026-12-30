/**
 * A count as it is, a share with four decimals. A share too small for four decimals keeps
 * three significant digits: a value that is not zero is never written as zero.
 */
export function formatNumber(value: number): string {
  if (Number.isInteger(value)) {
    return String(value);
  }
  return Math.abs(value) < 0.0001 ? value.toExponential(2) : value.toFixed(4);
}
