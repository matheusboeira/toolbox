import { Send, WandSparkles } from 'lucide-react';
import { useState } from 'react';
import { toast } from 'sonner';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE } from '@/lib/code-width.ts';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import { prettyBody } from './network-requests.ts';

const TEXT = 'col-start-1 row-start-1 m-0 whitespace-pre p-2 font-mono text-xs leading-relaxed';

export type BodyEditorProps = {
  initialText: string;
  isSending: boolean;
  onSend: (text: string) => void;
  onCancel: () => void;
};

/**
 * Both layers share one grid cell, so the colored copy sizes the box and the transparent textarea stretches over it.
 */
export function BodyEditor({ initialText, isSending, onSend, onCancel }: BodyEditorProps) {
  const { t } = useTranslation();
  const [text, setText] = useState(() => prettyBody(initialText).text);
  const lines = text.split('\n');
  const colored = useSyntaxColors('body.json', lines);

  function format() {
    const pretty = prettyBody(text);

    if (pretty.isJson) setText(pretty.text);
    else toast.error(t('debugger.network.invalidJson'));
  }

  return (
    <section aria-label={t('debugger.network.bodyEditor')} className="flex flex-col gap-1.5">
      <div className="flex items-center gap-1 font-medium text-muted-foreground">
        <span className="truncate">{t('debugger.network.bodyEditor')}</span>
        <Button type="button" variant="outline" size="xs" onClick={format} className="ml-auto">
          <WandSparkles aria-hidden />
          {t('debugger.network.format')}
        </Button>
      </div>
      <div className="grid max-h-96 overflow-auto rounded-md border bg-background" style={{ tabSize: TAB_SIZE }}>
        <pre aria-hidden className={TEXT}>
          {lines.map((line, index) => {
            const number = index + 1;
            const tokens = colored?.[index];
            const isCurrent = tokens?.map((token) => token.content).join('') === line;
            return (
              <div key={number}>
                <HighlightedText text={line} ranges={[]} tokens={isCurrent ? tokens : undefined} />
                {line === '' && '\n'}
              </div>
            );
          })}
        </pre>
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          aria-label={t('debugger.network.bodyEditor')}
          spellCheck={false}
          wrap="off"
          className={`${TEXT} resize-none overflow-hidden bg-transparent text-transparent caret-foreground outline-none selection:bg-primary/40 selection:text-transparent`}
        />
      </div>
      <div className="flex justify-end gap-1.5">
        <Button type="button" variant="ghost" size="xs" onClick={onCancel}>
          {t('debugger.network.cancel')}
        </Button>
        <Button type="button" size="xs" disabled={isSending} onClick={() => onSend(text)}>
          <Send aria-hidden />
          {t('debugger.network.send')}
        </Button>
      </div>
    </section>
  );
}
