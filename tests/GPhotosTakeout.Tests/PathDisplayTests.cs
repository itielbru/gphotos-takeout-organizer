using GPhotosTakeout.Core.IO;
using Xunit;

namespace GPhotosTakeout.Tests;

public class PathDisplayTests
{
    [Fact]
    public void Isolate_WrapsEverySeparatorInLrm_AndKeepsTheRestUntouched()
    {
        var lrm = PathDisplay.Lrm;
        var r = PathDisplay.Isolate(@"C:\תמונות\בדיקה/a.zip");

        Assert.Equal($@"C:{lrm}\{lrm}תמונות{lrm}\{lrm}בדיקה{lrm}/{lrm}a.zip", r);
    }

    [Fact]
    public void Isolate_RoundTripsToTheOriginalOnceMarksAreRemoved()
    {
        const string path = @"D:\a b\טייקאוט-2023\x.zip";
        Assert.Equal(path, PathDisplay.Isolate(path).Replace(PathDisplay.Lrm.ToString(), ""));
    }

    [Theory]
    [InlineData(@"C:\a\b\x.zip", @"C:\a\b", "x.zip")]
    [InlineData("C:/a/x.zip", "C:/a", "x.zip")]
    [InlineData(@"C:\x.zip", "C:", "x.zip")]
    [InlineData("x.zip", "", "x.zip")]
    [InlineData(@"C:\תמונות משפחה\טייקאוט.zip", @"C:\תמונות משפחה", "טייקאוט.zip")]
    public void Split_SeparatesFolderAndFileName(string path, string folder, string file)
    {
        var (f, n) = PathDisplay.Split(path);
        Assert.Equal(folder, f);
        Assert.Equal(file, n);
    }
}
