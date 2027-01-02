import { expect, test } from 'vitest';
import { quality, sample } from '../src/app/live';

test('latency boundaries and disconnection', () => {
  expect([50,51,100,101,200,201,null].map(ms => quality(ms).label))
    .toEqual(['Отличное','Хорошее','Хорошее','Среднее','Среднее','Плохое','Недоступно']);
});

test('one spike is filtered and reconnection resets the window', () => {
  const values: number[] = [];
  for (const ms of [33,34,32,31]) sample(values,ms);
  expect(sample(values,800)).toBe(33);
  expect(sample(values,null)).toBeNull();
  expect(sample(values,201)).toBe(201);
});
