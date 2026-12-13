using System.Globalization;
using GPhotosTakeout.Core.Pipeline;
using Xunit;

namespace GPhotosTakeout.Tests;

public class ProgressTextTests
{
    private static ProcessingProgress P(string phase, int total, int processed, double elapsed) =>
        new() { Phase = phase, Total = total, Processed = processed, ElapsedSeconds = elapsed };

    private static string Eta(ProcessingProgress p)
    {
        var old = CultureInfo.CurrentCulture;
        CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
        try { return ProgressText.FormatEta(p, "files/s", "left ~"); }
        finally { CultureInfo.CurrentCulture = old; }
    }

    [Fact]
    public void FormatEta_NonProcessingPhase_IsEmpty() =>
        Assert.Equal("", Eta(P("Indexing", 100, 50, 10)));

    [Fact]
    public void FormatEta_NothingProcessedYet_ShowsZeroRateOnly() =>
        Assert.Equal("0.0 files/s", Eta(P("Processing", 100, 0, 0)));

    [Fact]
    public void FormatEta_UnderOneSecond_ShowsZeroClock() =>
        // 99 of 100 at 99 files/s -> 0.0101 s remaining.
        Assert.Equal("99.0 files/s · left ~00:00:00", Eta(P("Processing", 100, 99, 1)));

    [Fact]
    public void FormatEta_Normal_ShowsRateAndClock() =>
        // 10 files/s, 90 left -> 9 s.
        Assert.Equal("10.0 files/s · left ~00:00:09", Eta(P("Processing", 100, 10, 1)));

    [Fact]
    public void FormatEta_AllDone_NoRemainingPart() =>
        Assert.Equal("10.0 files/s", Eta(P("Processing", 10, 10, 1)));

    [Fact]
    public void FormatEta_OverOneDay_CurrentBehaviorDropsTheDays()
    {
        // 1 file/s, 90000 left = 25 h. The "hh" format wraps at 24 h, so this shows
        // 01:00:00. Pinned as-is for a no-behavior-change extraction; see PR notes.
        Assert.Equal("1.0 files/s · left ~01:00:00", Eta(P("Processing", 90001, 1, 1)));
    }

    [Theory]
    [InlineData("Indexing", "I")]
    [InlineData("Matching", "M")]
    [InlineData("Processing", "P")]
    [InlineData("Other", "Other")]
    public void TranslatePhase_MapsKnownNamesAndPassesUnknownThrough(string phase, string expected) =>
        Assert.Equal(expected, ProgressText.TranslatePhase(phase, "I", "M", "P"));
}
