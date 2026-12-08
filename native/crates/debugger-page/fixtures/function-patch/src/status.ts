export enum StatusPedido {
  Aberto = 'aberto',
  Aprovado = 'aprovado',
}

export function of<T>(value: T) {
  return { subscribe: (next: (value: T) => void) => next(value) };
}
