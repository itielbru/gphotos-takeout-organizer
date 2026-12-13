using GPhotosTakeout.Core.IO;
using Xunit;

namespace GPhotosTakeout.Tests;

public class PathDisplayTests
{
    private const string Lrm = "\u200E";

    [Fact]
    public void ForBidi_LatinPath_IsUnchanged() =>
        Assert.Equal(@"C:\Users\me\takeout-001.zip", PathDisplay.ForBidi(@"C:\Users\me\takeout-001.zip"));

    [Theory]
    [InlineData(null, "")]
    [InlineData("", "")]
    public void ForBidi_NullOrEmpty_ReturnsEmpty(string? input, string expected) =>
        Assert.Equal(expected, PathDisplay.ForBidi(input));

    [Fact]
    public void ForBidi_HebrewSegments_GetLeftToRightMarkAfterEverySeparator()
    {
        var result = PathDisplay.ForBidi(@"C:\תמונות משפחה\בדיקה\טייקאוט.zip");

        Assert.Equal($@"C:\{Lrm}תמונות משפחה\{Lrm}בדיקה\{Lrm}טייקאוט.zip", result);
    }

    [Fact]
    public void ForBidi_OnlyAddsMarks_TextIsOtherwiseIdentical()
    {
        const string path = @"D:\a\שם בעברית\b\c.zip";

        Assert.Equal(path, PathDisplay.ForBidi(path).Replace(Lrm, ""));
    }

    [Fact]
    public void ForBidi_ForwardSlashSeparators_AreHandledToo() =>
        Assert.Equal($"a/{Lrm}שלום/{Lrm}b", PathDisplay.ForBidi("a/שלום/b"));
}
