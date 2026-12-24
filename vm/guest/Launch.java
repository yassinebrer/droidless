import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.content.res.*;
import android.os.*;
import android.util.DisplayMetrics;
import android.view.*;
import dalvik.system.DexClassLoader;
import java.lang.reflect.*;
import org.xmlpull.v1.XmlPullParser;

public class Launch extends ContextWrapper {
    static final String APK="/data/app.apk";
    static final String NS="http://schemas.android.com/apk/res/android";
    Resources res;
    String pkg,activity;
    ApplicationInfo info;
    ClassLoader loader;
    Application application;
    public Launch(){ super(null); }
    public Resources getResources(){return res;}
    public AssetManager getAssets(){return res.getAssets();}
    public String getPackageName(){return pkg;}
    public ApplicationInfo getApplicationInfo(){return info;}
    public ClassLoader getClassLoader(){return loader;}
    public Context getApplicationContext(){return application;}
    public Object getSystemService(String key){return null;}
    public String getPackageCodePath(){return APK;}
    public String getPackageResourcePath(){return APK;}

    void read() throws Exception {
        AssetManager am=AssetManager.class.newInstance();
        int cookie=(Integer)AssetManager.class.getMethod("addAssetPath", String.class).invoke(am,APK);
        if (cookie==0) throw new IllegalArgumentException("Cannot read package");
        DisplayMetrics dm=new DisplayMetrics();
        dm.setToDefaults();dm.widthPixels=360;dm.heightPixels=640;
        Configuration cfg=new Configuration();
        cfg.setToDefaults();
        res=new Resources(am,dm,cfg);
        XmlResourceParser xml=am.openXmlResourceParser(cookie,"AndroidManifest.xml");
        String candidate=null;
        boolean main=false,launcher=false;
        int theme=android.R.style.Theme_Material_Light_NoActionBar;
        while(xml.next()!=XmlPullParser.END_DOCUMENT) {
            String tag=xml.getName();
            if(xml.getEventType()==XmlPullParser.START_TAG) {
                if("manifest".equals(tag)) pkg=xml.getAttributeValue(null,"package");
                if("application".equals(tag)) theme=xml.getAttributeResourceValue(NS,"theme",theme);
                if("activity".equals(tag)) candidate=xml.getAttributeValue(NS,"name");
                if("intent-filter".equals(tag)){main=false;launcher=false;}
                String name=xml.getAttributeValue(NS,"name");
                if("action".equals(tag)&&Intent.ACTION_MAIN.equals(name))main=true;
                if("category".equals(tag)&&Intent.CATEGORY_LAUNCHER.equals(name))launcher=true;
            }else if(xml.getEventType()==XmlPullParser.END_TAG){
                if("intent-filter".equals(tag)&&candidate!=null&&main&&launcher){activity=candidate;break;}
                if("activity".equals(tag))candidate=null;
            }
        }
        xml.close();
        if(activity==null)throw new IllegalArgumentException("No launcher activity");
        if(activity.startsWith("."))activity=pkg+activity;
        else if(!activity.contains("."))activity=pkg+"."+activity;
        System.out.println("Launcher: "+activity);
        info=new ApplicationInfo();
        info.packageName=pkg;info.sourceDir=APK;info.publicSourceDir=APK;info.targetSdkVersion=25;info.theme=theme;
        loader=new DexClassLoader(APK,"/data/local/tmp",null,Launch.class.getClassLoader());
    }
    static void set(Activity a,String key,Object value)throws Exception{
        Field field=Activity.class.getDeclaredField(key);
        field.setAccessible(true);field.set(a,value);
    }
    void run() throws Exception{
        read();
        Instrumentation inst=new Instrumentation();
        application=inst.newApplication(loader,"android.app.Application",this);
        inst.callApplicationOnCreate(application);
        Intent intent=new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setClassName(pkg,activity);
        Activity a=inst.newActivity(loader,activity,intent);
        Method attach=ContextWrapper.class.getDeclaredMethod("attachBaseContext",Context.class);
        attach.setAccessible(true);attach.invoke(a,this);
        a.setIntent(intent);
        set(a,"mApplication",application);
        set(a,"mComponent",intent.getComponent());
        set(a,"mInstrumentation",inst);
        ActivityInfo ai=new ActivityInfo();
        ai.applicationInfo=info;ai.packageName=pkg;ai.name=activity;
        set(a,"mActivityInfo",ai);
        a.setTheme(info.theme);
        inst.callActivityOnCreate(a,null);
        System.out.println("DROIDLESS:apk");
    }
    public static void main(String[] args){
        try{
            System.out.println("DROIDLESS:framework");
            if(Looper.myLooper()==null)Looper.prepareMainLooper();
            new Launch().run();
        }catch(Throwable t){t.printStackTrace();System.exit(1);}
    }
}
