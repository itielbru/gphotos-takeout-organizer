using GPhotosTakeout.Core.IO;
using Xunit;

namespace GPhotosTakeout.Tests;

public class ZipInputFilterTests
{
    [Fact]
    public void Split_KeepsZipsAnyCase_AndRejectsEverythingElse()
    {
        var r = ZipInputFilter.Split([@"C:\a\takeout-1.zip", @"C:\a\TAKEOUT-2.ZIP", @"C:\a\notes.txt", @"C:\a\photo.jpg", @"C:\a\x.zip.bak"]);

        Assert.Equal([@"C:\a\takeout-1.zip", @"C:\a\TAKEOUT-2.ZIP"], r.Zips);
        Assert.Equal([@"C:\a\notes.txt", @"C:\a\photo.jpg", @"C:\a\x.zip.bak"], r.Rejected);
    }

    [Fact]
    public void Split_Empty_ReturnsNothing()
    {
        var r = ZipInputFilter.Split([]);
        Assert.Empty(r.Zips);
        Assert.Empty(r.Rejected);
    }
}
