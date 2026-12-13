using System.Globalization;

namespace GPhotosTakeout.Core.Pipeline;

/// <summary>
/// Pure text helpers for progress display, kept free of any UI or localization
/// types so they are testable on any OS. Callers pass in the localized fragments.
/// </summary>
public static class ProgressText
{
    /// <summary>
    /// "rate · remaining" line for the Processing phase; empty for other phases.
    /// The rate uses the current culture (as the UI always did); the clock part is invariant.
    /// </summary>
    public static string FormatEta(ProcessingProgress p, string filesPerSecLabel, string remainingPrefix)
    {
        ArgumentNullException.ThrowIfNull(p);
        if (p.Phase != "Processing")
            return "";
        var rate = string.Create(CultureInfo.CurrentCulture, $"{p.ItemsPerSecond:F1} {filesPerSecLabel}");
        if (p.EtaSeconds is { } secs)
        {
            var t = TimeSpan.FromSeconds(secs);
            // Total hours, not the hours component, so 25 h does not wrap to 01.
            var eta = string.Create(CultureInfo.InvariantCulture, $"{(long)t.TotalHours:00}:{t.Minutes:00}:{t.Seconds:00}");
            return $"{rate} · {remainingPrefix}{eta}";
        }
        return rate;
    }

    /// <summary>Maps a pipeline phase name to its localized label; unknown names pass through.</summary>
    public static string TranslatePhase(string phase, string indexing, string matching, string processing) => phase switch
    {
        "Indexing" => indexing,
        "Matching" => matching,
        "Processing" => processing,
        _ => phase,
    };
}
