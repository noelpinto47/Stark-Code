import javax.tools.*;
import java.util.*;

public class Helper {
    public static void main(String[] args) throws Exception {
        String outDir = args[args.length - 1];
        List<String> files = Arrays.asList(args).subList(0, args.length - 1);

        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        if (compiler == null) {
            System.err.println("{\"error\":\"no_compiler_found\"}");
            System.exit(2);
        }

        DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
        StandardJavaFileManager fm = compiler.getStandardFileManager(diagnostics, null, null);
        Iterable<? extends JavaFileObject> units = fm.getJavaFileObjectsFromStrings(files);

        JavaCompiler.CompilationTask task = compiler.getTask(
            null, fm, diagnostics, List.of("-d", outDir), null, units);
        task.call();

        for (Diagnostic<? extends JavaFileObject> d : diagnostics.getDiagnostics()) {
            System.out.printf(
                "{\"file\":\"%s\",\"line\":%d,\"column\":%d,\"severity\":\"%s\",\"message\":%s}%n",
                d.getSource() == null ? "" : d.getSource().getName(),
                d.getLineNumber(), d.getColumnNumber(), d.getKind(),
                jsonString(d.getMessage(null)));
        }
        fm.close();
    }
    static String jsonString(String s) { return "\"" + s.replace("\\","\\\\").replace("\"","\\\"") + "\""; }
}
