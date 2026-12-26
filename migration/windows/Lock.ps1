# Files that open an account travel locked with the password of the person. They are locked while they
# are read, so no plain copy of them is ever written. Each locked file: the 8 bytes UOSLOCK1, 16 bytes
# salt, 16 bytes IV, AES-256-CBC, then an HMAC-SHA256 over everything before it. The keys come from
# PBKDF2-HMAC-SHA256: 32 bytes for AES and 32 for the HMAC.

Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Security;
using System.Security.Cryptography;
using System.Text;

public sealed class MoveLock : IDisposable {
    const int Rounds = 600000;
    static readonly byte[] Mark = Encoding.ASCII.GetBytes("UOSLOCK1");
    readonly byte[] salt = Random(16);
    readonly byte[] aesKey = new byte[32];
    readonly byte[] macKey = new byte[32];

    public MoveLock(SecureString password) {
        byte[] keys = Derive(password, salt, 64);
        Buffer.BlockCopy(keys, 0, aesKey, 0, 32);
        Buffer.BlockCopy(keys, 32, macKey, 0, 32);
        Array.Clear(keys, 0, keys.Length);
    }

    public void Dispose() {
        Array.Clear(aesKey, 0, aesKey.Length);
        Array.Clear(macKey, 0, macKey.Length);
    }

    // How long a file is after it was locked.
    public static long Length(long bytes) { return 40 + (bytes / 16 + 1) * 16 + 32; }

    // Locks a file and reads it back. Gives the checksum of the original and of the locked file.
    public string[] WriteFile(string from, string to) {
        // Others may read the file, but one that is being written is not safe to copy.
        using (FileStream source = new FileStream(from, FileMode.Open, FileAccess.Read, FileShare.Read, 1 << 16))
            return Write(source, to);
    }

    public string[] WriteBytes(byte[] data, string to) {
        using (MemoryStream source = new MemoryStream(data, false)) return Write(source, to);
    }

    string[] Write(Stream source, string to) {
        byte[] buffer = new byte[1 << 18];
        string plain;
        using (HashAlgorithm sum = new SHA256Cng())
        using (HMAC mac = new HMACSHA256(macKey))
        using (SymmetricAlgorithm aes = Aes())
        using (FileStream file = new FileStream(to, FileMode.CreateNew, FileAccess.Write, FileShare.None, 1 << 16)) {
            aes.GenerateIV();
            Stream both = new Both(file, mac);
            both.Write(Mark, 0, 8);
            both.Write(salt, 0, 16);
            both.Write(aes.IV, 0, 16);
            using (ICryptoTransform turn = aes.CreateEncryptor()) {
                CryptoStream box = new CryptoStream(both, turn, CryptoStreamMode.Write);
                int count;
                while ((count = source.Read(buffer, 0, buffer.Length)) > 0) {
                    sum.TransformBlock(buffer, 0, count, null, 0);
                    box.Write(buffer, 0, count);
                }
                box.FlushFinalBlock();
            }
            sum.TransformFinalBlock(buffer, 0, 0);
            mac.TransformFinalBlock(buffer, 0, 0);
            file.Write(mac.Hash, 0, 32);
            plain = Hex(sum.Hash);
        }
        Array.Clear(buffer, 0, buffer.Length);
        return new string[] { plain, Check(to, plain) };
    }

    // Opens the locked file again in memory. What cannot be opened now could not be opened later.
    string Check(string path, string plain) {
        byte[] buffer = new byte[1 << 18];
        using (HashAlgorithm whole = new SHA256Cng())
        using (HashAlgorithm sum = new SHA256Cng())
        using (HMAC mac = new HMACSHA256(macKey))
        using (SymmetricAlgorithm aes = Aes())
        using (FileStream file = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read, 1 << 16)) {
            byte[] head = new byte[40];
            byte[] end = new byte[32];
            Fill(file, head, 40);
            whole.TransformBlock(head, 0, 40, null, 0);
            mac.TransformBlock(head, 0, 40, null, 0);
            byte[] iv = new byte[16];
            Buffer.BlockCopy(head, 24, iv, 0, 16);
            aes.IV = iv;
            using (ICryptoTransform turn = aes.CreateDecryptor())
            using (CryptoStream box = new CryptoStream(new Into(sum), turn, CryptoStreamMode.Write)) {
                for (long rest = file.Length - 72; rest > 0; ) {
                    int count = (int) Math.Min(rest, buffer.Length);
                    Fill(file, buffer, count);
                    whole.TransformBlock(buffer, 0, count, null, 0);
                    mac.TransformBlock(buffer, 0, count, null, 0);
                    box.Write(buffer, 0, count);
                    rest -= count;
                }
                box.FlushFinalBlock();
            }
            Fill(file, end, 32);
            whole.TransformFinalBlock(end, 0, 32);
            sum.TransformFinalBlock(buffer, 0, 0);
            mac.TransformFinalBlock(buffer, 0, 0);
            if (Hex(end) != Hex(mac.Hash) || Hex(sum.Hash) != plain)
                throw new IOException("The copy is not identical to the original.");
            return Hex(whole.Hash);
        }
    }

    // Whether the password opens a file that the browser extension saved. Gives the first letters of
    // what is in it, where the names of the browser and of its profile stand, or null.
    public static string OpenStart(string path, SecureString password) {
        byte[] file = File.ReadAllBytes(path);
        if (file.Length < 52 || Encoding.ASCII.GetString(file, 0, 8) != "UOSMOVE1") return null;
        byte[] fileSalt = new byte[16];
        Buffer.BlockCopy(file, 8, fileSalt, 0, 16);
        byte[] key = Derive(password, fileSalt, 32);
        byte[] plain = OpenGcm(file, key);
        Array.Clear(key, 0, key.Length);
        if (plain == null) return null;
        string start = Encoding.UTF8.GetString(plain, 0, Math.Min(plain.Length, 1024));
        Array.Clear(plain, 0, plain.Length);
        return start;
    }

    // --- Small parts ---

    SymmetricAlgorithm Aes() {
        AesCryptoServiceProvider aes = new AesCryptoServiceProvider();
        aes.KeySize = 256; aes.Mode = CipherMode.CBC; aes.Padding = PaddingMode.PKCS7; aes.Key = aesKey;
        return aes;
    }

    static byte[] Random(int count) {
        byte[] bytes = new byte[count];
        using (RandomNumberGenerator source = RandomNumberGenerator.Create()) source.GetBytes(bytes);
        return bytes;
    }

    static string Hex(byte[] bytes) { return BitConverter.ToString(bytes).Replace("-", "").ToLowerInvariant(); }

    static void Fill(Stream stream, byte[] buffer, int count) {
        for (int at = 0; at < count; ) {
            int read = stream.Read(buffer, at, count - at);
            if (read <= 0) throw new IOException("The copy is not identical to the original.");
            at += read;
        }
    }

    // Writes to the file and to the HMAC at once.
    sealed class Both : Into {
        readonly Stream file;
        public Both(Stream file, HashAlgorithm sum) : base(sum) { this.file = file; }
        public override void Write(byte[] buffer, int at, int count) {
            base.Write(buffer, at, count);
            file.Write(buffer, at, count);
        }
    }

    class Into : Stream {
        readonly HashAlgorithm sum;
        public Into(HashAlgorithm sum) { this.sum = sum; }
        public override void Write(byte[] buffer, int at, int count) { sum.TransformBlock(buffer, at, count, null, 0); }
        public override bool CanRead { get { return false; } }
        public override bool CanSeek { get { return false; } }
        public override bool CanWrite { get { return true; } }
        public override void Flush() { }
        public override long Length { get { throw new NotSupportedException(); } }
        public override long Position { get { throw new NotSupportedException(); } set { throw new NotSupportedException(); } }
        public override int Read(byte[] buffer, int at, int count) { throw new NotSupportedException(); }
        public override long Seek(long at, SeekOrigin from) { throw new NotSupportedException(); }
        public override void SetLength(long value) { throw new NotSupportedException(); }
    }

    // --- Windows itself: the key of a password, and AES-GCM ---

    static byte[] Derive(SecureString password, byte[] salt, int count) {
        IntPtr text = IntPtr.Zero, provider = IntPtr.Zero;
        char[] letters = new char[password.Length];
        byte[] bytes = null;
        byte[] key = new byte[count];
        try {
            text = Marshal.SecureStringToGlobalAllocUnicode(password);
            Marshal.Copy(text, letters, 0, letters.Length);
            bytes = Encoding.UTF8.GetBytes(letters);
            Ask(BCryptOpenAlgorithmProvider(out provider, "SHA256", null, 8));
            Ask(BCryptDeriveKeyPBKDF2(provider, bytes, bytes.Length, salt, salt.Length, Rounds, key, count, 0));
        } finally {
            if (text != IntPtr.Zero) Marshal.ZeroFreeGlobalAllocUnicode(text);
            if (provider != IntPtr.Zero) BCryptCloseAlgorithmProvider(provider, 0);
            Array.Clear(letters, 0, letters.Length);
            if (bytes != null) Array.Clear(bytes, 0, bytes.Length);
        }
        return key;
    }

    static byte[] OpenGcm(byte[] file, byte[] key) {
        IntPtr provider = IntPtr.Zero, handle = IntPtr.Zero;
        GCHandle all = GCHandle.Alloc(file, GCHandleType.Pinned);
        try {
            Ask(BCryptOpenAlgorithmProvider(out provider, "AES", null, 0));
            byte[] mode = Encoding.Unicode.GetBytes("ChainingModeGCM\0");
            Ask(BCryptSetProperty(provider, "ChainingMode", mode, mode.Length, 0));
            Ask(BCryptGenerateSymmetricKey(provider, out handle, IntPtr.Zero, 0, key, key.Length, 0));
            int count = file.Length - 52;
            GcmInfo info = new GcmInfo();
            info.Size = Marshal.SizeOf(typeof(GcmInfo));
            info.Version = 1;
            info.Nonce = Marshal.UnsafeAddrOfPinnedArrayElement(file, 24);
            info.NonceSize = 12;
            info.Extra = Marshal.UnsafeAddrOfPinnedArrayElement(file, 0);
            info.ExtraSize = 36;
            info.Tag = Marshal.UnsafeAddrOfPinnedArrayElement(file, file.Length - 16);
            info.TagSize = 16;
            byte[] plain = new byte[count];
            int done;
            int answer = BCryptDecrypt(handle, Marshal.UnsafeAddrOfPinnedArrayElement(file, 36), count, ref info, null, 0, plain, count, out done, 0);
            if (answer != 0) { Array.Clear(plain, 0, count); return null; }
            return plain;
        } finally {
            all.Free();
            if (handle != IntPtr.Zero) BCryptDestroyKey(handle);
            if (provider != IntPtr.Zero) BCryptCloseAlgorithmProvider(provider, 0);
        }
    }

    static void Ask(int answer) { if (answer != 0) throw new CryptographicException(answer); }

    [StructLayout(LayoutKind.Sequential)]
    struct GcmInfo {
        public int Size, Version;
        public IntPtr Nonce; public int NonceSize;
        public IntPtr Extra; public int ExtraSize;
        public IntPtr Tag; public int TagSize;
        public IntPtr Spare; public int SpareSize, ExtraDone;
        public long DataDone;
        public int Flags;
    }

    [DllImport("bcrypt.dll", CharSet = CharSet.Unicode)]
    static extern int BCryptOpenAlgorithmProvider(out IntPtr provider, string id, string maker, int flags);
    [DllImport("bcrypt.dll")]
    static extern int BCryptCloseAlgorithmProvider(IntPtr provider, int flags);
    [DllImport("bcrypt.dll")]
    static extern int BCryptDeriveKeyPBKDF2(IntPtr provider, byte[] password, int passwordSize, byte[] salt, int saltSize, long rounds, byte[] key, int keySize, int flags);
    [DllImport("bcrypt.dll", CharSet = CharSet.Unicode)]
    static extern int BCryptSetProperty(IntPtr item, string name, byte[] value, int size, int flags);
    [DllImport("bcrypt.dll")]
    static extern int BCryptGenerateSymmetricKey(IntPtr provider, out IntPtr key, IntPtr room, int roomSize, byte[] secret, int secretSize, int flags);
    [DllImport("bcrypt.dll")]
    static extern int BCryptDestroyKey(IntPtr key);
    [DllImport("bcrypt.dll")]
    static extern int BCryptDecrypt(IntPtr key, IntPtr input, int inputSize, ref GcmInfo info, byte[] iv, int ivSize, byte[] output, int outputSize, out int done, int flags);
}
'@

# The folder "locked" of a package while it is written. Names and paths stand only in its index.
function New-LockedFolder([string] $Folder, [Security.SecureString] $Password) {
    [void] [IO.Directory]::CreateDirectory("\\?\$Folder\locked")
    return [pscustomobject]@{
        Folder = "\\?\$Folder\locked"; Key = New-Object MoveLock $Password
        Files = New-Object Collections.Generic.List[object]
    }
}

# Locks one thing. $Entry says what it is (program, folder, kind, from, to). The source is a path or bytes.
function Add-LockedFile($Locked, $Entry, $Source, $Sums) {
    $blob = '{0:D4}' -f ($Locked.Files.Count + 1)
    $target = "$($Locked.Folder)\$blob"
    try {
        $sum = $(if ($Source -is [byte[]]) { $Locked.Key.WriteBytes($Source, $target) } else { $Locked.Key.WriteFile($Source, $target) })
    } catch {
        [IO.File]::Delete($target)
        throw
    }
    $line = [ordered]@{ blob = $blob }
    foreach ($name in $Entry.Keys) { $line[$name] = $Entry[$name] }
    $line.bytes = $(if ($Source -is [byte[]]) { $Source.LongLength } else { (New-Object IO.FileInfo $Source).Length })
    $line.sha256 = $sum[0]
    $Locked.Files.Add($line)
    $Sums.Add("$($sum[1])  locked/$blob")
}

# Writes the index. After that nothing more can be added. A folder with nothing in it is taken away.
function Close-LockedFolder($Locked, $Sums) {
    if (-not $Locked.Files.Count) { [IO.Directory]::Delete($Locked.Folder); return }
    $text = ConvertTo-Json ([ordered]@{ version = 1; files = $Locked.Files.ToArray() }) -Depth 4 -Compress
    $sum = $Locked.Key.WriteBytes([Text.Encoding]::UTF8.GetBytes($text), "$($Locked.Folder)\index")
    $Sums.Add("$($sum[1])  locked/index")
}

# The browser and the profile of a file with sign-ins, or nothing when the password does not open it.
function Read-SignInFile([string] $Path, [Security.SecureString] $Password) {
    $start = [MoveLock]::OpenStart($Path, $Password)
    if (-not $start) { return }
    $text = '"((?:[^"\\]|\\.)*)"'
    [pscustomobject]@{
        Browser = $(if ($start -match "^\{[^{\[]*?`"browser`":$text") { "`"$($Matches[1])`"" | ConvertFrom-Json } else { '' })
        Profile = $(if ($start -match "^\{[^{\[]*?`"profile`":$text") { "`"$($Matches[1])`"" | ConvertFrom-Json } else { '' })
    }
}
