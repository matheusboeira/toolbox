import { useEffect, useState } from 'react';

export function useDebouncedValue<Value>(value: Value, delayMilliseconds: number): Value {
  const [settled, setSettled] = useState(value);

  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), delayMilliseconds);

    return () => clearTimeout(timer);
  }, [value, delayMilliseconds]);

  return settled;
}
