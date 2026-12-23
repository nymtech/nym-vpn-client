import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useTranslation } from 'react-i18next';
import { Button, ButtonIconNew, PageAnim, Spinner } from '../../../ui';
import { useClipboard } from '../../../hooks';

// Ids only go up, even after a page reload: the backend takes a cancel as covering earlier runs too
let lastRunId = 0;

function Diagnostic() {
  const { t } = useTranslation('settings');
  const { copy } = useClipboard();

  // Starts true: the run begins as soon as the page opens
  const [diagnosticRunning, setDiagnosticRunning] = useState(true);
  const [diagnosticResult, setDiagnosticResult] = useState<string | null>(null);
  // Every finished run leaves either a report or nothing, so failure is derived, not stored
  const diagnosticFailed = !diagnosticRunning && !diagnosticResult;
  const [shareLoading, setShareLoading] = useState(false);
  // The run this screen is waiting for; a cancelled run no longer matches it
  const runIdRef = useRef<number | null>(null);
  // Re-run unmounts while a run is going, so focus goes back to it when a re-run ends
  const rerunRef = useRef<HTMLButtonElement>(null);
  const refocusRerunRef = useRef(false);

  const handleRunDiagnostic = useCallback(async () => {
    const runId = (lastRunId = Math.max(Date.now(), lastRunId + 1));
    runIdRef.current = runId;
    setDiagnosticRunning(true);
    setDiagnosticResult(null);
    let result: string | null = null;
    try {
      const report = await invoke('run_diagnostic', {
        runId,
        params: {
          gateway: null,
          skipDns: false,
          skipHttp: false,
          skipHybridTransport: false,
        },
      });
      result = JSON.stringify(report, null, 2);
    } catch (error) {
      console.error('failed to run diagnostic', error);
    }
    if (runIdRef.current !== runId) return;
    runIdRef.current = null;
    setDiagnosticResult(result);
    setDiagnosticRunning(false);
  }, []);

  // Leaving the page cancels the run, so it does not go on in the background
  useEffect(() => {
    handleRunDiagnostic();
    return () => {
      if (!runIdRef.current) return;
      invoke('cancel_diagnostic', { runId: runIdRef.current });
      runIdRef.current = null;
    };
  }, [handleRunDiagnostic]);

  useEffect(() => {
    if (diagnosticRunning || !refocusRerunRef.current) return;
    refocusRerunRef.current = false;
    rerunRef.current?.focus();
  }, [diagnosticRunning]);

  const handleRerun = () => {
    refocusRerunRef.current = true;
    handleRunDiagnostic();
  };

  const handleShareReport = async () => {
    if (!diagnosticResult) return;

    setShareLoading(true);
    try {
      await invoke('share_diagnostic', {
        report: JSON.parse(diagnosticResult),
      });
    } catch (error) {
      console.error('failed to share diagnostic report', error);
    } finally {
      setShareLoading(false);
    }
  };

  return (
    <PageAnim className="flex h-full flex-col">
      <div className="flex min-h-0 flex-1 flex-col gap-6">
        {diagnosticRunning && (
          <div
            className="flex justify-center pt-6"
            role="status"
            aria-label={t('diagnostic.running')}
          >
            <Spinner className="border-brand-primary! border-b-transparent!" />
          </div>
        )}
        {!diagnosticRunning && (
          <Button ref={rerunRef} onClick={handleRerun}>
            {t('diagnostic.rerun')}
          </Button>
        )}
        {diagnosticFailed && (
          <p className="text-status-error text-center text-sm" role="alert">
            {t('diagnostic.failed')}
          </p>
        )}
        {!diagnosticRunning && diagnosticResult && (
          <>
            <Button
              variant="outlined"
              onClick={handleShareReport}
              disabled={shareLoading}
              loading={shareLoading}
            >
              {t('diagnostic.share')}
            </Button>
            <div className="dark:bg-surface-elev flex min-h-0 flex-1 flex-col space-y-4 rounded-lg bg-white p-6">
              <div className="flex items-center justify-between">
                <span className="text-text-primary text-base">
                  {t('diagnostic.report-title')}
                </span>
                <ButtonIconNew
                  className="self-start"
                  icon="content_copy"
                  onClick={() => copy(diagnosticResult, false)}
                  clickFeedback
                  size="small"
                  // noDefaultSize
                />
              </div>
              <div className="min-h-0 flex-1 overflow-y-auto">
                <pre className="text-text-secondary font-mono text-xs wrap-break-word whitespace-pre-wrap">
                  {diagnosticResult}
                </pre>
              </div>
            </div>
          </>
        )}
      </div>
    </PageAnim>
  );
}

export default Diagnostic;
