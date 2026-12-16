package io.github.xuckless.parallax.appstorage;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.KeyStore;
import java.security.MessageDigest;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/*
 * Ported from 0xtlt/prismsdk crates/prism-cli/platform/android/java/dev/prism/PrismSecurity.java @ d8dad48 (Secrets:
 * file, keystore, aesKey, set and get of kind 0). MIT OR Apache-2.0, used under MIT, see third_party/prism/LICENSE.
 * Copyright (c) 2026 Prism contributors. Dropped: the biometric kind, the device owner checks, sign-in, PrismHost and
 * PrismDevice's reply and fail (values are returned, failures thrown).
 */

/**
 * Secrets and the app's folders for Rust (parallax-app-storage), with framework APIs only: AES-256-GCM with a key that
 * never leaves the Android Keystore; the ciphertext lives in the app's files ({@code files/secure}; the key stays on the
 * device, so a restored backup of that folder cannot be read: exclude it from backups).
 */
public final class SecureStore {
    private SecureStore() {}

    private static final String STORE = "AndroidKeyStore";
    private static final String AES_ALIAS = "parallax.appstorage.secure";

    /** {@code {files, cache}}: where the app keeps its own files and what the system may clear. */
    public static String[] folders(Context context) {
        return new String[] {context.getFilesDir().getAbsolutePath(), context.getCacheDir().getAbsolutePath()};
    }

    private static File file(Context context, String key) throws Exception {
        File dir = new File(context.getFilesDir(), "secure");
        dir.mkdirs();
        byte[] h = MessageDigest.getInstance("SHA-256").digest(key.getBytes(StandardCharsets.UTF_8));
        StringBuilder name = new StringBuilder();
        for (byte b : h) name.append(String.format("%02x", b));
        return new File(dir, name.toString());
    }

    private static KeyStore keystore() throws Exception {
        KeyStore ks = KeyStore.getInstance(STORE);
        ks.load(null);
        return ks;
    }

    private static SecretKey aesKey() throws Exception {
        KeyStore ks = keystore();
        if (ks.containsAlias(AES_ALIAS)) return (SecretKey) ks.getKey(AES_ALIAS, null);
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
        g.init(new KeyGenParameterSpec.Builder(AES_ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return g.generateKey();
    }

    /** Stores {@code value} under {@code key}: {@code [0][iv 12][AES-GCM]}. Throws when the Keystore or the disk fails. */
    public static void set(Context context, String key, String value) throws Exception {
        Cipher aes = Cipher.getInstance("AES/GCM/NoPadding");
        aes.init(Cipher.ENCRYPT_MODE, aesKey());
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(0);
        out.write(aes.getIV());
        out.write(aes.doFinal(value.getBytes(StandardCharsets.UTF_8)));
        File f = file(context, key), tmp = new File(f.getPath() + ".tmp~");
        try (FileOutputStream o = new FileOutputStream(tmp)) { o.write(out.toByteArray()); }
        if (!tmp.renameTo(f)) throw new java.io.IOException("rename failed");
    }

    /** The value under {@code key}, or null when there is none. */
    public static String get(Context context, String key) throws Exception {
        File f = file(context, key);
        if (!f.exists()) return null;
        ByteBuffer b = ByteBuffer.wrap(Files.readAllBytes(f.toPath()));
        if (b.get() != 0) throw new java.io.IOException("not a plain secret (the biometric kind is another crate's)");
        byte[] iv = new byte[12];
        b.get(iv);
        byte[] ct = new byte[b.remaining()];
        b.get(ct);
        Cipher aes = Cipher.getInstance("AES/GCM/NoPadding");
        aes.init(Cipher.DECRYPT_MODE, aesKey(), new GCMParameterSpec(128, iv));
        return new String(aes.doFinal(ct), StandardCharsets.UTF_8);
    }

    /** Deletes the value under {@code key}; nothing happens when there is none. */
    public static void remove(Context context, String key) throws Exception {
        file(context, key).delete();
    }
}
