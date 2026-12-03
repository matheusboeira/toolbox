import { cn } from 'cn';
import { Braces, Maximize2, Minimize2, RotateCcw, Trash2 } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useId } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { Switch } from '@/components/ui/switch.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE } from '@/lib/code-width.ts';
import { HighlightedText } from '../search/HighlightedText.tsx';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import { indentUnit } from './code-indent.ts';
import { typeIndentKey, typeLineBreak, typePairKey } from './indent-keys.ts';
import { BODY_MODES, type BodyMode, type MockRule, SCRIPT_TEMPLATE } from './mock-rules.ts';
import { jsonErrorLine, scriptHeader } from './mock-script.ts';
import { prettyBody } from './network-requests.ts';

const HINT = 'text-[0.7rem] text-muted-foreground';

const CODE_TEXT = 'col-start-1 row-start-1 m-0 whitespace-pre font-mono text-xs leading-5';

/**
 * Only the extension matters: it picks the grammar the colors come from.
 */
const LANGUAGE_FILES: Readonly<Record<BodyMode, string>> = { json: 'mock.json', javascript: 'mock.js' };

export type MockBodyEditorProps = {
  draft: MockRule;
  onChange: (changed: Partial<MockRule>) => void;
  onCopyRealResponse: () => void;
  scriptError: string | undefined;
  isExpanded: boolean;
  onToggleExpanded: () => void;
};

export function MockBodyEditor({ draft, onChange, isExpanded, ...rest }: MockBodyEditorProps) {
  const { t } = useTranslation();
  const isScript = draft.bodyMode === 'javascript';

  return (
    <div className={cn('flex flex-col gap-1.5', isExpanded && 'min-h-0 flex-1')}>
      <div className="flex items-center gap-2">
        <span className="text-[0.7rem] text-muted-foreground">{t('debugger.mocks.body')}</span>
        <ToggleGroup
          type="single"
          variant="outline"
          size="sm"
          spacing={0}
          value={draft.bodyMode}
          onValueChange={(value) => onChange({ bodyMode: BODY_MODES.find((mode) => mode === value) ?? draft.bodyMode })}
          aria-label={t('debugger.mocks.bodyMode')}
        >
          {BODY_MODES.map((mode) => (
            <ToggleGroupItem key={mode} value={mode} className="h-6 px-2 text-xs data-[state=on]:bg-selected">
              {t(`debugger.mocks.bodyModes.${mode}`)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <BodyTools draft={draft} onChange={onChange} isExpanded={isExpanded} onToggleExpanded={rest.onToggleExpanded} />
      </div>
      {isScript ? (
        <ScriptFields draft={draft} onChange={onChange} isExpanded={isExpanded} scriptError={rest.scriptError} />
      ) : (
        <JsonFields
          draft={draft}
          onChange={onChange}
          isExpanded={isExpanded}
          onCopyRealResponse={rest.onCopyRealResponse}
        />
      )}
    </div>
  );
}

type ToolsProps = Pick<MockBodyEditorProps, 'draft' | 'onChange' | 'isExpanded' | 'onToggleExpanded'>;

function BodyTools({ draft, onChange, isExpanded, onToggleExpanded }: ToolsProps) {
  const { t } = useTranslation();
  const canFormat = draft.body.trim() !== '' && jsonErrorLine(draft.body) === undefined;

  return (
    <div className="ml-auto flex gap-0.5">
      {draft.bodyMode === 'json' ? (
        <>
          <ToolButton
            label={t('debugger.mocks.format')}
            isDisabled={!canFormat}
            onClick={() => onChange({ body: prettyBody(draft.body).text })}
          >
            <Braces aria-hidden />
          </ToolButton>
          <ToolButton label={t('debugger.mocks.clear')} onClick={() => onChange({ body: '' })}>
            <Trash2 aria-hidden />
          </ToolButton>
        </>
      ) : (
        <ToolButton label={t('debugger.mocks.restoreTemplate')} onClick={() => onChange({ script: SCRIPT_TEMPLATE })}>
          <RotateCcw aria-hidden />
        </ToolButton>
      )}
      <ToolButton
        label={t(isExpanded ? 'debugger.mocks.collapse' : 'debugger.mocks.expand')}
        onClick={onToggleExpanded}
      >
        {isExpanded ? <Minimize2 aria-hidden /> : <Maximize2 aria-hidden />}
      </ToolButton>
    </div>
  );
}

type ToolButtonProps = { label: string; isDisabled?: boolean; onClick: () => void; children: ReactNode };

function ToolButton({ label, isDisabled = false, onClick, children }: ToolButtonProps) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon-xs"
      aria-label={label}
      title={label}
      disabled={isDisabled}
      onClick={onClick}
    >
      {children}
    </Button>
  );
}

type JsonFieldsProps = Pick<MockBodyEditorProps, 'draft' | 'onChange' | 'isExpanded' | 'onCopyRealResponse'>;

function JsonFields({ draft, onChange, isExpanded, onCopyRealResponse }: JsonFieldsProps) {
  const { t } = useTranslation();
  const errorLine = jsonErrorLine(draft.body);

  return (
    <>
      <Button
        type="button"
        variant="link"
        size="xs"
        className="h-auto self-start p-0 text-primary-ink"
        onClick={onCopyRealResponse}
      >
        {t('debugger.mocks.useRealResponse')}
      </Button>
      <CodeArea
        value={draft.body}
        onChange={(body) => onChange({ body })}
        label={t('debugger.mocks.body')}
        language="json"
        errorLine={errorLine}
        isExpanded={isExpanded}
      />
      {errorLine !== undefined && (
        <p className="text-[0.7rem] text-destructive">{t('debugger.mocks.invalidJson', { line: errorLine })}</p>
      )}
    </>
  );
}

type ScriptFieldsProps = Pick<MockBodyEditorProps, 'draft' | 'onChange' | 'isExpanded' | 'scriptError'>;

function ScriptFields({ draft, onChange, isExpanded, scriptError }: ScriptFieldsProps) {
  const { t } = useTranslation();
  const callApiId = useId();

  return (
    <>
      <label htmlFor={callApiId} className="flex items-center gap-2">
        <Switch
          id={callApiId}
          size="sm"
          checked={draft.isCallingApi}
          onCheckedChange={(isCallingApi) => onChange({ isCallingApi })}
        />
        {t('debugger.mocks.callApi')}
      </label>
      <p className={HINT}>{t(draft.isCallingApi ? 'debugger.mocks.callApiOn' : 'debugger.mocks.callApiOff')}</p>
      <CodeArea
        value={draft.script}
        onChange={(script) => onChange({ script })}
        label={t('debugger.mocks.bodyModes.javascript')}
        language="javascript"
        prefix={scriptHeader()}
        suffix="}"
        isExpanded={isExpanded}
      />
      {scriptError === undefined ? (
        <p className={HINT}>{t('debugger.mocks.scriptResult')}</p>
      ) : (
        <p className="break-words text-[0.7rem] text-destructive">
          {t('debugger.mocks.scriptFailed', { message: scriptError })}
        </p>
      )}
    </>
  );
}

type CodeAreaProps = {
  value: string;
  onChange: (value: string) => void;
  label: string;
  language: BodyMode;
  prefix?: string;
  suffix?: string;
  errorLine?: number | undefined;
  isExpanded: boolean;
};

/**
 * The gutter and the text scroll together, as one block, so the line numbers never drift from their lines. The
 * colored copy and the transparent textarea share one grid cell, as in the request body editor.
 */
function CodeArea({ value, onChange, label, language, prefix, suffix, errorLine, isExpanded }: CodeAreaProps) {
  const lines = value.split('\n');
  const fixedBefore = prefix === undefined ? 0 : 1;
  const lineCount = fixedBefore + lines.length + (suffix === undefined ? 0 : 1);
  const lineNumbers = Array.from({ length: lineCount }, (_, at) => at + 1);
  const errorAt = errorLine === undefined ? undefined : errorLine + fixedBefore;
  const indent = indentUnit(lines);

  function handleKey(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (typeIndentKey(event, indent) || typePairKey(event) || event.key !== 'Enter') return;
    typeLineBreak(event, indent);
  }

  return (
    <div
      className={cn(
        'overflow-auto rounded-lg border bg-muted/40 font-mono text-xs leading-5 focus-within:border-ring',
        isExpanded ? 'min-h-0 flex-1' : 'max-h-80',
      )}
      style={{ tabSize: TAB_SIZE }}
    >
      <div className={cn('grid min-w-fit grid-cols-[auto_1fr] py-1.5', isExpanded ? 'min-h-full' : 'min-h-40')}>
        <div aria-hidden className="select-none px-2 text-right text-muted-foreground/70 tabular-nums">
          {lineNumbers.map((lineNumber) => (
            <div key={lineNumber} className={cn(lineNumber === errorAt && 'text-destructive')}>
              {lineNumber}
            </div>
          ))}
        </div>
        <div className="flex flex-col pr-2">
          {prefix !== undefined && <div className="whitespace-pre text-muted-foreground">{prefix}</div>}
          <div className={cn('grid', suffix === undefined && 'flex-1')}>
            <ColoredLines lines={lines} language={language} />
            <textarea
              value={value}
              onChange={(event) => onChange(event.target.value)}
              onKeyDown={handleKey}
              aria-label={label}
              spellCheck={false}
              wrap="off"
              className={`${CODE_TEXT} resize-none overflow-hidden bg-transparent text-transparent caret-foreground outline-none selection:bg-primary/40 selection:text-transparent`}
            />
          </div>
          {suffix !== undefined && <div className="text-muted-foreground">{suffix}</div>}
        </div>
      </div>
    </div>
  );
}

function ColoredLines({ lines, language }: { lines: readonly string[]; language: BodyMode }) {
  const colored = useSyntaxColors(LANGUAGE_FILES[language], lines);

  return (
    <pre aria-hidden className={CODE_TEXT}>
      {lines.map((line, index) => {
        const lineNumber = index + 1;
        const tokens = colored?.[index];
        const isCurrent = tokens?.map((token) => token.content).join('') === line;

        return (
          <div key={lineNumber}>
            <HighlightedText text={line} ranges={[]} tokens={isCurrent ? tokens : undefined} />
            {line === '' && '\n'}
          </div>
        );
      })}
    </pre>
  );
}
