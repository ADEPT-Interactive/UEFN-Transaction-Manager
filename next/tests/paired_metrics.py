"""One definition for the observer and the offline readback. Never starts or observes a process."""
import statistics


def summarize(rows):
    totals={}
    for kind in ('legacy','native'):
        for phase in ('fresh','repeat'):
            items=[r for r in rows if r['app']==kind and r['profile']==phase]
            if not items:continue
            keys={'visibleMs':lambda r:r['visibleMs'],'catalogMs':lambda r:r['catalogMs'],
                  'sumWorkingSet':lambda r:r['settled']['sumWorkingSet'],'privateBytes':lambda r:r['settled']['privateBytes'],
                  'cpuAtCatalogMs':lambda r:r['atCatalog']['cpuMs'],'cpuSettledMs':lambda r:r['settled']['cpuMs'],'sampledPeakSumWorkingSet':lambda r:r['sampledPeakSumWorkingSet'],
                  'idleMsPerSecond':lambda r:r['idleCpuMs']/r['idleSeconds'],'settledCount':lambda r:r['settled']['processes']}
            totals[kind+'-'+phase]={k:round(statistics.median(map(fn,items)),2) for k,fn in keys.items()}
    return totals
