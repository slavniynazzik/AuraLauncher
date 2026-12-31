package ru.aura;

import com.bitaspire.pal.account.AccountUniqueIds;
import com.bitaspire.pal.auth.*;
import java.util.UUID;
import java.net.InetAddress;

public final class PalCompatibility {
    public static void main(String[] args) throws Exception {
        String base="com.bitaspire.pal.";
        Class.forName(base+"StorageServiceImpl").getDeclaredMethod("findPasswordHash",UUID.class);
        Class.forName(base+"StorageServiceImpl").getDeclaredMethod("savePasswordHash",UUID.class,PasswordHash.class);
        Class.forName(base+"AuthServiceImpl").getDeclaredField("hasher");
        Class.forName(base+"PALPlugin",false,PalCompatibility.class.getClassLoader()).getDeclaredMethod("getTwoFactorService");
        Class.forName(base+"TwoFactorServiceImpl").getDeclaredMethod("isEnabled",UUID.class);
        Class.forName(base+"TwoFactorServiceImpl").getDeclaredMethod("verifyTotp",UUID.class,String.class);
        String n="AuraTest";
        UUID id=AccountUniqueIds.offline(n);
        if(!UUID.nameUUIDFromBytes(("OfflinePlayer:"+n).getBytes(java.nio.charset.StandardCharsets.UTF_8)).equals(id))
            throw new AssertionError("offline UUID mismatch");
        var ip=InetAddress.getLoopbackAddress();
        String p=UUID.randomUUID().toString();
        String next=UUID.randomUUID().toString();
        var register=AuthRequest.register(id,n,p,p,ip).toBuilder().source(AuthSource.API).build();
        var change=AuthRequest.changePassword(id,n,p,next,ip).toBuilder().source(AuthSource.API).build();
        if(!p.equals(register.getConfirmation()) || !p.equals(change.getSecret()) ||
            !next.equals(change.getNewSecret())) throw new AssertionError();
        var ctor=Class.forName(base+"Pbkdf2PasswordHasher").getDeclaredConstructor();
        ctor.setAccessible(true);
        var verifier=(PasswordHasher)ctor.newInstance();
        var hash=verifier.hash(p.toCharArray());
        if(!verifier.verify(p.toCharArray(),hash) || verifier.verify(next.toCharArray(),hash))
            throw new AssertionError();
        System.out.println("PASS PAL 0.1.3 UUID, registration, password change request, verifier and internal API signatures");
    }
}
