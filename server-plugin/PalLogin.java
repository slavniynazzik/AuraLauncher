package ru.aura;

import com.bitaspire.pal.PALApi;
import com.bitaspire.pal.account.PALAccount;
import com.bitaspire.pal.auth.AuthSource;
import org.bukkit.Bukkit;
import org.bukkit.entity.Player;
import org.bukkit.event.*;
import org.bukkit.event.player.*;
import java.util.*;
import java.util.concurrent.CompletionStage;

final class PalLogin implements Listener {
    private final Bridge plugin;
    private final Api api;
    private final Set<UUID> automatic=new HashSet<>();
    PalLogin(Bridge plugin,Api api) { this.plugin=plugin; this.api=api; }

    static org.bukkit.command.Command palCommand() {
        var command=Bukkit.getCommandMap().getCommand("pal");
        var pal=Bukkit.getPluginManager().getPlugin("PAL");
        if(command==null || pal==null || !pal.isEnabled()) return null;
        if(command instanceof org.bukkit.command.PluginIdentifiableCommand c)
            return c.getPlugin()==pal?command:null;
        return command.getClass().getClassLoader()==pal.getClass().getClassLoader()?command:null;
    }

    @EventHandler(priority=EventPriority.MONITOR)
    public void join(PlayerJoinEvent event) {
        Player player=event.getPlayer();
        var host=player.getVirtualHost();
        var peer=player.getAddress();
        UUID id=player.getUniqueId();
        if(host==null || peer==null) return;
        var session=api.claim(host.getHostString(),player.getName(),id.toString(),peer.getAddress());
        if(session==null) return;
        Bukkit.getScheduler().runTaskAsynchronously(plugin,()->{
            try {
                api.checkVersion(session);
                Bukkit.getScheduler().runTaskLater(plugin,()->check(player,session),15L);
            } catch(Exception e) {
                plugin.getLogger().warning("PAL manual login: credentials changed or unavailable");
            }
        });
    }

    private boolean current(Player p) {
        return p.isOnline() && Bukkit.getPlayer(p.getUniqueId())==p && PALApi.isInitialized()
            && p.getUniqueId().toString().equals(api.allowed.get(p.getName()));
    }

    static CompletionStage<?> secondFactor(PALApi pal,UUID id) throws ReflectiveOperationException {
        var getter=pal.getClass().getDeclaredMethod("getTwoFactorService");
        getter.setAccessible(true);
        Object service=getter.invoke(pal);
        var lookup=service.getClass().getDeclaredMethod("isEnabled",UUID.class);
        lookup.setAccessible(true);
        return (CompletionStage<?>)lookup.invoke(service,id);
    }

    private void check(Player player,Api.Session session) {
        if(!current(player)) return;
        UUID id=player.getUniqueId();
        PALApi pal=PALApi.instance();
        String name=player.getName();
        if(pal.getSessionService().isAuthenticated(id)) return;
        try {
            var secondFactor=secondFactor(pal,id);
            pal.getAccountService().findById(id).thenCombine(secondFactor,(result,enabled)->{
                if(!Boolean.FALSE.equals(enabled) || result.isEmpty()) {
                    plugin.getLogger().info("PAL manual login for "+name+(!Boolean.FALSE.equals(enabled)?" (2FA)":" (no account)"));
                    return false;
                }
                PALAccount account=result.get();
                return id.equals(account.getUniqueId()) && name.equals(account.getName())
                    && account.getType()==PALAccount.Type.OFFLINE
                    && account.getStatus()==PALAccount.Status.REGISTERED;
            }).thenAccept(ok->{
                if(ok && plugin.isEnabled()) Bukkit.getScheduler().runTask(plugin,()->{
                    if(!api.sessions.containsValue(session) || !current(player) || pal.getSessionService().isAuthenticated(id)) return;
                    var command=palCommand();
                    if(command==null) {plugin.getLogger().warning("PAL command unavailable");return;}
                    automatic.add(id);
                    command.execute(Bukkit.getConsoleSender(),"pal",new String[]{"force-login",player.getName()});
                    Bukkit.getScheduler().runTaskLater(plugin,()->{
                        if(current(player) && pal.getSessionService().isAuthenticated(id))
                            plugin.getLogger().info("PAL confirmed AuraLauncher login for "+name);
                        else plugin.getLogger().warning("PAL login not confirmed for "+name);
                    },40L);
                });
            }).exceptionally(error->{plugin.getLogger().warning("PAL check failed; manual login required");return null;});
        } catch(ReflectiveOperationException | RuntimeException e) {
            plugin.getLogger().warning("PAL verification unavailable; manual login required");
        }
    }

    @EventHandler(priority=EventPriority.LOWEST)
    public void quit(PlayerQuitEvent event) {
        UUID id=event.getPlayer().getUniqueId();
        if(!automatic.remove(id) || !PALApi.isInitialized()) return;
        var sessions=PALApi.instance().getSessionService();
        if(sessions.getSession(id).filter(s->s.getSource()==AuthSource.ADMIN).isPresent())
            sessions.invalidate(id);
    }
}
