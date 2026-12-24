import java.util.Arrays;

public class Probe {
    public static void main(String[] args) throws Exception {
        String name = System.getProperty("java.vm.name");
        if (!"Dalvik".equals(name)) throw new AssertionError(name);
        System.out.println("DROIDLESS:art");
        int[] values = new int[262144];
        for (int i=0; i<values.length; i++) values[i] = values.length-i;
        Arrays.sort(values);
        if (values[0]!=1 || values[values.length-1]!=values.length) throw new AssertionError();
        System.out.println("runtime=" + name + " version=" + System.getProperty("java.vm.version"));
        System.out.println("sorted=" + values.length);
        System.out.println("DROIDLESS:workload");
    }
}
