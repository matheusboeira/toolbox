import { Check } from 'lucide-react';
import { type KeyboardEvent, useState } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { Kbd } from '@/components/ui/kbd.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE } from '@/lib/code-width.ts';
import { HighlightedText } from '../search/HighlightedText.tsx';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';

const TEXT = 'col-start-1 row-start-1 m-0 whitespace-pre p-0 font-mono text-xs leading-relaxed';

export type BlockEditorProps = {
  path: string;
  initialText: string;
  label: string;
  onSubmit: (text: string) => void;
  onCancel: () => void;
};

/**
 * Both layers share one grid cell, so the colored copy sizes the box and the transparent textarea stretches over it.
 */
export function BlockEditor({ path, initialText, label, onSubmit, onCancel }: BlockEditorProps) {
  const { t } = useTranslation();
  const [text, setText] = useState(initialText);
  const lines = text.split('\n');
  const colored = useSyntaxColors(path, lines);

  function handleKey(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === 'Escape') onCancel();
    if (event.key !== 'Enter' || !(event.ctrlKey || event.metaKey)) return;

    event.preventDefault();
    onSubmit(text);
  }

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-1.5 pb-1.5">
      <div className="grid rounded-sm bg-background outline outline-ring" style={{ tabSize: TAB_SIZE }}>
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
          // biome-ignore lint/a11y/noAutofocus: the editor appears because the user just asked to edit these lines.
          autoFocus
          value={text}
          aria-label={label}
          spellCheck={false}
          wrap="off"
          onChange={(event) => setText(event.target.value)}
          onKeyDown={handleKey}
          className={`${TEXT} resize-none overflow-hidden bg-transparent text-transparent caret-foreground outline-none selection:bg-primary/30 selection:text-transparent`}
        />
      </div>
      <div className="flex gap-1.5 font-sans">
        <Button type="button" size="xs" onClick={() => onSubmit(text)}>
          <Check aria-hidden />
          {t('debugger.lineEdit.apply')}
          <Kbd className="bg-primary-foreground/15 text-primary-foreground">Ctrl+Enter</Kbd>
        </Button>
        <Button type="button" variant="ghost" size="xs" onClick={onCancel}>
          {t('debugger.lineEdit.cancel')}
          <Kbd>Esc</Kbd>
        </Button>
      </div>
    </div>
  );
}
