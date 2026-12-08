import { formatDate, PREFIX } from './utils';

type Item = { price: number; quantity: number };

export class Cart {
  items: Item[] = [];

  total(): number {
    let sum = 0;
    for (const item of this.items) {
      sum += item.price * item.quantity;
    }
    return sum;
  }

  label(id: number): string {
    return PREFIX + id + ' ' + formatDate(new Date(0));
  }
}

export function discount(value: number, percent: number): number {
  return value - (value * percent) / 100;
}
