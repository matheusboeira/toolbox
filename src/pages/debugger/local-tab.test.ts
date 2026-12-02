import { describe, expect, it } from 'vitest';
import { localTab } from './local-tab.ts';

const tab = (targetId: string, url: string) => ({ targetId, title: targetId, url });

describe('localTab', () => {
  const tabs = [
    tab('mail', 'https://mail.example.com/'),
    tab('notes', 'http://localhost:9090/login'),
    tab('shop', 'http://127.0.0.1:4200/cart'),
  ];

  it('prefers the origin debugged last, else the first local tab', () => {
    expect(localTab(tabs, 'http://127.0.0.1:4200')?.targetId).toBe('shop');
    expect(localTab(tabs, 'http://localhost:3000')?.targetId).toBe('notes');
    expect(localTab(tabs, undefined)?.targetId).toBe('notes');
  });

  it('finds nothing without a local tab', () => {
    expect(
      localTab([tab('mail', 'https://mail.example.com/'), tab('blank', 'about:blank')], undefined),
    ).toBeUndefined();
  });
});
