package ru.aura;

import com.bitaspire.pal.PALApi;
import com.bitaspire.pal.account.*;
import com.bitaspire.pal.auth.*;
import org.bukkit.Bukkit;
import org.bukkit.event.*;
import org.bukkit.event.player.PlayerLoginEvent;
import java.net.InetAddress;
import java.util.*;
import java.util.concurrent.*;
import java.lang.reflect.*;

// PAL 0.1.3 exposes registration and password changes, but no session-free check.
final class PalIdentity implements Api.Identity, Listener {
    private final Bridge plugin;
    private final Set<UUID> registering=ConcurrentHashMap.newKeySet();
    PalIdentity(Bridge plugin) {
        this.plugin=plugin;
        Bukkit.getPluginManager().registerEvents(this,plugin);
    }

    @EventHandler(priority=EventPriority.HIGHEST)
    public void login(PlayerLoginEvent event) {
        if(registering.contains(event.getPlayer().getUniqueId()))
            event.disallow(PlayerLoginEvent.Result.KICK_OTHER,"Завершается регистрация. Подключитесь снова.");
    }

    static <T> T await(CompletionStage<T> operation) throws Exception {
        return operation.toCompletableFuture().get(6,TimeUnit.SECONDS);
    }
    private PALApi pal() {
        if(!PALApi.isInitialized()) throw new Api.Conflict("PAL ещё не готов. Повторите вход позже.");
        return PALApi.instance();
    }
    private PasswordHash credential(UUID id,String name) throws Exception {
        var pal=pal();
        var found=await(pal.getAccountService().findById(id));
        if(found.isEmpty()) {
            if(await(pal.getAccountService().findByName(name)).isPresent()) throw new SecurityException();
            return null;
        }
        PALAccount account=found.get();
        if(!account.getUniqueId().equals(id) || !account.getName().equals(name)
            || account.getType()!=PALAccount.Type.OFFLINE || account.getStatus()!=PALAccount.Status.REGISTERED)
            throw new SecurityException();
        Object storage=pal.getStorageService();
        Method lookup=storage.getClass().getDeclaredMethod("findPasswordHash",UUID.class);
        lookup.setAccessible(true);
        var value=(Optional<?>)await((CompletionStage<?>)lookup.invoke(storage,id));
        return (PasswordHash)value.orElseThrow(SecurityException::new);
    }
    private static String stamp(PasswordHash hash) throws Exception {
        return Api.digest("SHA-256",hash.getEncoded().getBytes(java.nio.charset.StandardCharsets.UTF_8));
    }
    public String version(UUID id,String name) throws Exception {
        var hash=credential(id,name);
        return hash==null?null:stamp(hash);
    }
    private void register(UUID id,String name,String password,InetAddress ip) throws Exception {
        if(!AccountUniqueIds.offline(name).equals(id) || password.length()<6 ||
            password.chars().anyMatch(Character::isWhitespace)) throw new SecurityException();
        var pal=pal();
        if(!registering.add(id)) throw new SecurityException();
        boolean started=false;
        try {
            if(Bukkit.getScheduler().callSyncMethod(plugin,()->Bukkit.getPlayer(id)!=null).get(3,TimeUnit.SECONDS))
                throw new Api.Conflict("Выйдите из игры перед регистрацией");
            var request=AuthRequest.register(id,name,password,password,ip).toBuilder().source(AuthSource.API).build();
            // The registration API starts a game session. Close it before allowing connections,
            // even if the HTTP caller times out.
            var result=pal.getAuthService().register(request).thenCompose(r->
                pal.getSessionService().invalidateAsync(id).thenApply(ignored->r));
            started=true;
            result.whenComplete((r,error)->{
                if(error==null) registering.remove(id);
                else plugin.getLogger().severe("PAL registration cleanup failed for "+name);
            });
            var response=await(result);
            if(!response.isSuccessful()) {
                plugin.getLogger().warning("PAL registration: "+response.getType());
                throw new Api.Conflict("PAL отклонил регистрацию. Проверьте требования к паролю и статус аккаунта.");
            }
        } finally { if(!started) registering.remove(id); }
    }
    public String verify(UUID id,String name,String password,InetAddress ip,boolean create) throws Exception {
        var hash=credential(id,name);
        if(hash==null && create) {
            register(id,name,password,ip);
            hash=credential(id,name);
        }
        if(hash==null) throw new SecurityException();
        var auth=pal().getAuthService();
        var field=auth.getClass().getDeclaredField("hasher");
        field.setAccessible(true);
        var verifier=(PasswordHasher)field.get(auth);
        char[] chars=password.toCharArray();
        try { if(!verifier.verify(chars,hash)) throw new SecurityException(); }
        finally {Arrays.fill(chars,(char)0);}
        return stamp(hash);
    }
    public void reset(UUID id,String name,String next,String expected,String otp) throws Exception {
        var pal=pal();
        if(!registering.add(id)) throw new SecurityException();
        try {
            Object enabled=await(PalLogin.secondFactor(pal,id));
            if(!Boolean.FALSE.equals(enabled)) {
                if(!Boolean.TRUE.equals(enabled) || !otp.matches("[0-9]{6}"))
                    throw new Api.Conflict("Нужен код 2FA PAL. Запросите новый код сброса.");
                var getter=pal.getClass().getDeclaredMethod("getTwoFactorService");
                getter.setAccessible(true);
                Object service=getter.invoke(pal);
                Method check=service.getClass().getDeclaredMethod("verifyTotp",UUID.class,String.class);
                check.setAccessible(true);
                if(!Boolean.TRUE.equals(await((CompletionStage<?>)check.invoke(service,id,otp))))
                    throw new Api.Conflict("Неверный код 2FA PAL. Запросите новый код сброса.");
            }
            var auth=pal.getAuthService();
            var field=auth.getClass().getDeclaredField("hasher");
            field.setAccessible(true);
            var hasher=(PasswordHasher)field.get(auth);
            char[] chars=next.toCharArray();
            PasswordHash hash;
            try { hash=hasher.hash(chars); } finally { Arrays.fill(chars,(char)0); }
            if(!expected.equals(version(id,name))) throw new SecurityException();
            var storage=pal.getStorageService();
            Method save=storage.getClass().getDeclaredMethod("savePasswordHash",UUID.class,PasswordHash.class);
            save.setAccessible(true);
            boolean valid=Bukkit.getScheduler().callSyncMethod(plugin,()-> {
                var player=Bukkit.getOfflinePlayer(id);
                return player.isWhitelisted() && !player.isBanned()
                    && !player.isOnline() && name.equals(player.getName());
            }).get(6,TimeUnit.SECONDS);
            if(!valid)throw new Api.Conflict("Игрок должен быть вне игры, без бана");
            await(pal.getSessionService().invalidateAsync(id));
            await((CompletionStage<?>)save.invoke(storage,id,hash));
        } finally { registering.remove(id); }
    }
    public void change(UUID id,String name,String old,String next,InetAddress ip) throws Exception {
        var pal=pal();
        if(!Boolean.FALSE.equals(await(PalLogin.secondFactor(pal,id))))
            throw new Api.Conflict("При включённой 2FA смените пароль в игре");
        var request=AuthRequest.changePassword(id,name,old,next,ip).toBuilder().source(AuthSource.API).build();
        if(!await(pal.getAuthService().changePassword(request)).isSuccessful())
            throw new Api.Conflict("PAL отклонил смену пароля. Проверьте текущий пароль и требования к новому.");
    }
}
