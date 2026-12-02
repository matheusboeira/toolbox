import { describe, expect, it } from 'vitest';
import { type CdpEvent, createCdpClient } from './cdp.ts';

function fakeBrowser() {
  const sent: { id: number; method: string; sessionId?: string }[] = [];
  const events: CdpEvent[] = [];
  const client = createCdpClient(
    (text) => {
      sent.push(JSON.parse(text));
      return Promise.resolve();
    },
    (event) => events.push(event),
  );

  return { client, sent, events };
}

describe('createCdpClient', () => {
  it('answers each call with its own result, in any order', async () => {
    const { client, sent } = fakeBrowser();
    const first = client.call('Target.getTargets');
    const second = client.call('Debugger.enable', {}, 'session-1');

    expect(sent.map((message) => message.sessionId)).toEqual([undefined, 'session-1']);
    client.receive(JSON.stringify({ id: sent[1]?.id, result: { debuggerId: 'd' } }));
    client.receive(JSON.stringify({ id: sent[0]?.id, result: { targetInfos: [] } }));

    await expect(first).resolves.toEqual({ targetInfos: [] });
    await expect(second).resolves.toEqual({ debuggerId: 'd' });
  });

  it('rejects calls the browser refused, and all waiting calls when the connection ends', async () => {
    const { client, sent } = fakeBrowser();
    const refused = client.call('Debugger.stepOver');
    const waiting = client.call('Debugger.resume');

    client.receive(JSON.stringify({ id: sent[0]?.id, error: { message: 'not paused' } }));
    client.failAll('closed');

    await expect(refused).rejects.toThrow('not paused');
    await expect(waiting).rejects.toThrow('closed');
  });

  it('passes events on with their session', () => {
    const { client, events } = fakeBrowser();

    client.receive(JSON.stringify({ method: 'Debugger.resumed', params: {}, sessionId: 's' }));

    expect(events).toEqual([{ method: 'Debugger.resumed', params: {}, sessionId: 's' }]);
  });
});
