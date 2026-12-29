import { formatNumber } from './numberText';

describe('the text of a number', () => {
  it('never writes a share that is not zero as zero', () => {
    expect(formatNumber(5)).toBe('5');
    expect(formatNumber(0)).toBe('0');
    expect(formatNumber(0.013888)).toBe('0.0139');
    expect(formatNumber(0.0001)).toBe('0.0001');
    expect(formatNumber(0.00009999)).toBe('1.00e-4');
    expect(formatNumber(0.0000291736057346)).toBe('2.92e-5');
    expect(formatNumber(-0.0000291736057346)).toBe('-2.92e-5');
  });
});
