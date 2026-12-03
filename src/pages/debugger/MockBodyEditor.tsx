import { cn } from 'cn';
import { Braces, Maximize2, Minimize2, Play, RotateCcw, Trash2 } from 'lucide-react';
import { useId } from 'react';
import { ToolButton } from '@/components/ToolButton.tsx';
import { Button } from '@/components/ui/button.tsx';
import { Switch } from '@/components/ui/switch.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { CodeArea } from './CodeArea.tsx';
import { BODY_MODES, type MockRule, SCRIPT_TEMPLATE } from './mock-rules.ts';
import { jsonErrorLine, scriptHeader } from './mock-script.ts';
import { prettyBody } from './network-requests.ts';

const HINT = 'text-[0.7rem] text-muted-foreground';

export type MockBodyEditorProps = {
  draft: MockRule;
  onChange: (changed: Partial<MockRule>) => void;
  onCopyRealResponse: () => void;
  onTest: () => void;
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
        <BodyTools
          draft={draft}
          onChange={onChange}
          isExpanded={isExpanded}
          onToggleExpanded={rest.onToggleExpanded}
          onTest={rest.onTest}
        />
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

type ToolsProps = Pick<MockBodyEditorProps, 'draft' | 'onChange' | 'isExpanded' | 'onToggleExpanded' | 'onTest'>;

function BodyTools({ draft, onChange, isExpanded, onToggleExpanded, onTest }: ToolsProps) {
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
        <>
          <ToolButton label={t('debugger.mocks.test.action')} onClick={onTest}>
            <Play aria-hidden />
          </ToolButton>
          <ToolButton label={t('debugger.mocks.restoreTemplate')} onClick={() => onChange({ script: SCRIPT_TEMPLATE })}>
            <RotateCcw aria-hidden />
          </ToolButton>
        </>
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
